import type {
  ActionReason,
  CommandResult,
  ReportQueue,
  ReportView,
} from "@liar/admin-protocol";
import { useEffect, useRef, useState } from "preact/hooks";
import { matchPath, playerPath } from "../routes";
import type { ReportsQuery } from "../services/api";
import { count, NO_VALUE, short } from "../services/format";
import {
  hoursWaited,
  OVERDUE_HOURS,
  REPORT_FILTERS,
  type ReportFilter,
} from "../services/reports";
import { dateTime } from "../services/time";
import { AppLink } from "../ui/atoms/AppLink";
import { Button } from "../ui/atoms/Button";
import { MatchId } from "../ui/atoms/MatchId";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin, useSession } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { Tile } from "../ui/molecules/Tile";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";
import { ActionDialog, DismissDialog, targetName } from "./ReportDialogs";

type Open = { kind: "action" | "dismiss"; report: ReportView };
interface Done {
  result: CommandResult;
  resolved: boolean;
}

function Summary({ queue }: { queue: ReportQueue }) {
  const { t, locale } = useAdmin();
  const { summary } = queue;
  return (
    <section class="tiles" aria-label={t("report.summary")}>
      <Tile label={t("report.open")} value={count(summary.open, locale)} />
      <Tile
        label={t("report.received_day")}
        value={count(summary.received_day, locale)}
      />
      <Tile
        label={t("report.overdue")}
        value={count(summary.overdue, locale)}
        tone={summary.overdue > 0 ? "danger" : undefined}
      />
      <DecisionTime summary={summary} />
    </section>
  );
}

/** KR3 asks for 48 hours at p90; open reports are not in it, so the overdue count sits beside it. */
const DECISION_TARGET = 48 * 3600;

function DecisionTime({ summary }: { summary: ReportQueue["summary"] }) {
  const { t, locale } = useAdmin();
  const p90 = summary.resolution_p90;
  if (p90 === null)
    return (
      <Tile
        label={t("report.p90")}
        value={NO_VALUE}
        detail={t("report.p90_none")}
      />
    );
  return (
    <Tile
      label={t("report.p90")}
      value={t("report.p90_value", {
        hours: count(Math.floor(p90 / 3600), locale),
        minutes: Math.floor((p90 % 3600) / 60),
      })}
      detail={t("report.p90_detail", {
        count: count(summary.resolved_month, locale),
      })}
      tone={p90 > DECISION_TARGET ? "danger" : undefined}
    />
  );
}

function Context({ report }: { report: ReportView }) {
  const { t } = useAdmin();
  if (report.context_kind === "match")
    return (
      <AppLink href={matchPath(report.context_id)} class="context-link">
        {t("report.context_match")} <MatchId id={report.context_id} />
      </AppLink>
    );
  return (
    <span class="mono" title={report.context_id}>
      {t("report.context_room")} {short(report.context_id)}
    </span>
  );
}

/** How a decided report ended, or the buttons that decide an open one. */
function Decision({
  report,
  can,
  onOpen,
}: {
  report: ReportView;
  can: boolean;
  onOpen(open: Open): void;
}) {
  const { t, label, locale } = useAdmin();
  const named = {
    name: targetName(report, t),
    reason: label("action_reason", report.reason),
  };
  const { resolution } = report;
  if (resolution) {
    const reason =
      resolution.outcome === "dismissed"
        ? label("dismiss_reason", resolution.reason)
        : label("action_reason", resolution.reason);
    return (
      <>
        <span class="cell-line">
          {t(`report.outcome_${resolution.outcome}`)} · {reason}
        </span>
        <span class="cell-line caption">
          {report.resolved_by ?? NO_VALUE}
          {report.resolved_at !== null &&
            ` · ${dateTime(report.resolved_at, locale)}`}
        </span>
      </>
    );
  }
  if (!can) return <span class="caption">{NO_VALUE}</span>;
  return (
    <div class="table__actions">
      <Button
        variant="primary"
        aria-label={t("report.act_on", named)}
        onClick={() => onOpen({ kind: "action", report })}
      >
        {t("report.act_short")}
      </Button>
      <Button
        aria-label={t("report.dismiss_on", named)}
        onClick={() => onOpen({ kind: "dismiss", report })}
      >
        {t("report.dismiss")}
      </Button>
    </div>
  );
}

function Row({
  report,
  now,
  can,
  onOpen,
}: {
  report: ReportView;
  now: number;
  can: boolean;
  onOpen(open: Open): void;
}) {
  const { t, label, locale } = useAdmin();
  const hours = hoursWaited(report, now);
  const late = report.status === "open" && hours >= OVERDUE_HOURS;
  return (
    <tr>
      <td class={`mono ${late ? "overdue" : ""}`}>
        {t("report.hours", { hours: count(hours, locale) })}
      </td>
      <td>
        <span class={`reason reason--${report.reason}`}>
          {label("action_reason", report.reason)}
        </span>
      </td>
      <th scope="row">
        <AppLink href={playerPath(report.target_id)} class="strong">
          {targetName(report, t)}
        </AppLink>
        <span class="table__id mono caption">{short(report.target_id)}</span>
      </th>
      <td>
        {report.reported_text === null ? (
          NO_VALUE
        ) : (
          <span class="quoted">“{report.reported_text}”</span>
        )}
      </td>
      <td>
        <Context report={report} />
      </td>
      <td class="mono">{count(report.target_reports, locale)}</td>
      <td>
        <Decision report={report} can={can} onOpen={onOpen} />
      </td>
    </tr>
  );
}

/** Reports from the last 90 days. Who sent one is never shown; the sender is told nothing. */
export function Reports() {
  const { services, t, label, locale } = useAdmin();
  const { permissions } = useSession();
  const can = permissions.includes("issue_sanctions");
  const [filter, setFilter] = useState<ReportFilter>("open");
  const [reason, setReason] = useState<ActionReason>();
  const [after, setAfter] = useState<string>();
  const [open, setOpen] = useState<Open>();
  const [done, setDone] = useState<Done>();
  const query: ReportsQuery = {
    ...(filter !== "open" && { status: filter }),
    ...(reason && { reason }),
    ...(after && { after }),
  };
  const [queue, reload] = useResource(() => services.api.reports(query));
  const asked = useRef(JSON.stringify(query));
  useEffect(() => {
    const now = JSON.stringify(query);
    if (asked.current === now) return;
    asked.current = now;
    void reload();
  }, [filter, reason, after]);
  const tableId = "report-table";

  const outcome = {
    onClose: () => setOpen(undefined),
    onFailed: (code: string) => {
      if (code === "not_found") void reload();
    },
    onDone: (result: CommandResult, resolved: boolean) => {
      setOpen(undefined);
      setDone({ result, resolved });
      void reload();
    },
  };
  const message = done
    ? done.resolved
      ? t(`report.done_${done.result}`)
      : t("report.measure_failed", {
          why: t(`command.done_${done.result}`),
        })
    : "";

  return (
    <PageLayout title={t("report.title")} caption={t("report.caption")}>
      <div class="stack">
        {done && (
          <Notice
            tone={
              done.resolved && done.result === "applied" ? "success" : "warning"
            }
          >
            {message}
          </Notice>
        )}
        {open?.kind === "action" && (
          <ActionDialog report={open.report} {...outcome} />
        )}
        {open?.kind === "dismiss" && (
          <DismissDialog report={open.report} {...outcome} />
        )}
        {queue.value && <Summary queue={queue.value} />}
        <div class="report-filters">
          <div role="tablist" aria-label={t("report.status")} class="tabs">
            {REPORT_FILTERS.map((item) => (
              <button
                key={item}
                type="button"
                role="tab"
                class="tab"
                aria-selected={filter === item}
                aria-controls={tableId}
                onClick={() => {
                  setAfter(undefined);
                  setFilter(item);
                }}
              >
                {t(`report.filter_${item}`)}
                {item === "open" && queue.value && (
                  <span class="tab__count">
                    {" "}
                    {count(queue.value.summary.open, locale)}
                  </span>
                )}
              </button>
            ))}
          </div>
          <fieldset class="reason-filters">
            <legend class="visually-hidden">{t("report.reason_filter")}</legend>
            {queue.value?.summary.by_reason.map((item) => (
              <button
                key={item.reason}
                type="button"
                class="chip chip--toggle"
                aria-pressed={reason === item.reason}
                onClick={() => {
                  setAfter(undefined);
                  setReason(reason === item.reason ? undefined : item.reason);
                }}
              >
                {label("action_reason", item.reason)}{" "}
                <span class="mono">{count(item.open, locale)}</span>
              </button>
            ))}
          </fieldset>
        </div>
        <section class="card" id={tableId} aria-labelledby="report-list">
          <header class="card__head">
            <h2 id="report-list">{t(`report.filter_${filter}`)}</h2>
            <span class="caption">
              {t(filter === "open" ? "report.oldest" : "report.newest")}
            </span>
          </header>
          <Loaded resource={queue} reload={() => void reload()}>
            {(value) =>
              value.reports.length === 0 ? (
                <p class="resource-state caption">{t("report.none")}</p>
              ) : (
                <TableScroll
                  label={t("report.title")}
                  busy={queue.kind === "loading"}
                >
                  <thead>
                    <tr>
                      <th scope="col">{t("report.waited")}</th>
                      <th scope="col">{t("report.reason")}</th>
                      <th scope="col">{t("report.target")}</th>
                      <th scope="col">{t("report.text")}</th>
                      <th scope="col">{t("report.context")}</th>
                      <th scope="col">{t("report.target_reports")}</th>
                      <th scope="col">{t("report.decision")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {value.reports.map((report) => (
                      <Row
                        key={report.id}
                        report={report}
                        now={value.now}
                        can={can}
                        onOpen={(next) => {
                          setDone(undefined);
                          setOpen(next);
                        }}
                      />
                    ))}
                  </tbody>
                </TableScroll>
              )
            }
          </Loaded>
          {queue.value && (queue.value.next || after) && (
            <div class="card__foot">
              {after && (
                <Button
                  disabled={queue.kind === "loading"}
                  onClick={() => setAfter(undefined)}
                >
                  {t("live.first")}
                </Button>
              )}
              {queue.value.next && (
                <Button
                  disabled={queue.kind === "loading"}
                  onClick={() => setAfter(queue.value?.next ?? undefined)}
                >
                  {t("report.next")}
                </Button>
              )}
            </div>
          )}
        </section>
        <p class="caption">{t("report.privacy")}</p>
      </div>
    </PageLayout>
  );
}
