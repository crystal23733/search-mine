import {
  AUDIT_ACTIONS,
  type AuditAction,
  type AuditEventView,
  type AuditOutcome,
  type AuditReconciliation,
} from "@liar/admin-protocol";
import { useEffect, useRef, useState } from "preact/hooks";
import type { AuditFilter } from "../services/api";
import { count, percent, short } from "../services/format";
import { dateTime, dayStart, zoneName } from "../services/time";
import { OutcomeText } from "../ui/atoms/Badge";
import { Button } from "../ui/atoms/Button";
import { Field } from "../ui/atoms/Field";
import { useAdmin, useSession } from "../ui/context";
import { ResourceState } from "../ui/molecules/ResourceState";
import { TableScroll } from "../ui/molecules/TableScroll";
import { PageLayout } from "../ui/templates/PageLayout";
import { Loaded } from "../ui/molecules/Loaded";
import { Tile } from "../ui/molecules/Tile";
import { useResource } from "../ui/useResource";
import { useTask } from "../ui/useTask";
import { Notice } from "../ui/atoms/Notice";

const OUTCOMES: readonly AuditOutcome[] = [
  "succeeded",
  "denied",
  "failed",
  "requested",
];
const NO_FILTER = {
  operator: "",
  action: "",
  outcome: "",
  from: "",
  until: "",
};
type Choices = typeof NO_FILTER;

function query(choices: Choices): AuditFilter {
  return {
    operator: choices.operator || undefined,
    action: (choices.action as AuditAction) || undefined,
    outcome: (choices.outcome as AuditOutcome) || undefined,
    from: dayStart(choices.from),
    // The chosen last day is included.
    until: dayStart(choices.until, 1),
  };
}

/** A command is recorded with the reason the player is told, which has its own names. */
const REASON_PREFIXES = [
  "reason",
  "action_reason",
  "reversal_reason",
  "service_reason",
  "dismiss_reason",
  "void_reason",
];

function Detail({ event }: { event: AuditEventView }) {
  const { t, label, locale } = useAdmin();
  const { from, to, role, duration, result, memo } = event.detail;
  const { notice_kind, starts_at, ends_at, locales, enabled } = event.detail;
  const at = (seconds: string) => dateTime(Number(seconds), locale);
  const span =
    ends_at &&
    t("audit.window", {
      from: starts_at ? at(starts_at) : t("time.now"),
      to: at(ends_at),
    });
  const change = from && to ? t("audit.role_change", { from, to }) : role;
  const code = event.reason_code;
  const reason =
    code &&
    (REASON_PREFIXES.map((prefix) => label(prefix, code)).find(
      (text) => text !== code,
    ) ??
      code);
  const parts = [
    reason,
    change,
    duration && label("duration", duration),
    notice_kind && label("notice_kind", notice_kind),
    span,
    locales,
    enabled && t(enabled === "true" ? "audit.switch_on" : "audit.switch_off"),
    result && label("command_result", result),
    memo && t("audit.memo", { memo }),
  ].filter(Boolean);
  return parts.length > 0 ? (
    <span class="caption"> · {parts.join(" · ")}</span>
  ) : null;
}

function OperatorFilter({
  value,
  onChange,
}: {
  value: string;
  onChange(id: string): void;
}) {
  const { services, t } = useAdmin();
  const [operators] = useResource(services.api.operators);
  return (
    <Field label={t("audit.operator")}>
      {(control) => (
        <select
          {...control}
          value={value}
          onChange={(event) => onChange(event.currentTarget.value)}
        >
          <option value="">{t("audit.any")}</option>
          {operators.value?.map((operator) => (
            <option key={operator.id} value={operator.id}>
              {operator.display_name}
            </option>
          ))}
        </select>
      )}
    </Field>
  );
}

function Matched({ week }: { week: AuditReconciliation }) {
  const { t, locale } = useAdmin();
  const label = t("audit.reconcile_match");
  // A week without commands has nothing to compare; it is not a full match.
  if (week.receipts === 0)
    return <Tile label={label} value={t("audit.reconcile_none")} />;
  return (
    <Tile
      label={label}
      value={percent(week.audited, week.receipts)}
      detail={t("audit.reconcile_detail", {
        receipts: count(week.receipts, locale),
        audited: count(week.audited, locale),
      })}
      tone={week.audited === week.receipts ? "good" : "danger"}
    />
  );
}

function Missing({ week }: { week: AuditReconciliation }) {
  const { t, locale } = useAdmin();
  if (week.missing.length === 0) return null;
  const rest = week.receipts - week.audited - week.missing.length;
  return (
    <>
      <TableScroll label={t("audit.reconcile_missing")}>
        <thead>
          <tr>
            <th scope="col">{t("audit.reconcile_kind")}</th>
            <th scope="col">{t("audit.reconcile_accepted")}</th>
            <th scope="col">{t("audit.reconcile_key")}</th>
          </tr>
        </thead>
        <tbody>
          {week.missing.map((row) => (
            <tr key={row.command_key}>
              <td class="mono">{row.command_kind}</td>
              <td class="mono">{dateTime(row.accepted_at, locale)}</td>
              <td class="mono" title={row.command_key}>
                {short(row.command_key)}
              </td>
            </tr>
          ))}
        </tbody>
      </TableScroll>
      {rest > 0 && (
        <p class="caption">
          {t("audit.reconcile_more", { count: count(rest, locale) })}
        </p>
      )}
      <p class="caption">{t("audit.reconcile_help")}</p>
    </>
  );
}

/** KR2: opened weekly by an owner. Reading it is not audited, like the log beneath it. */
function Reconciliation() {
  const { services, t, locale } = useAdmin();
  const [week, reload] = useResource(() => services.api.reconciliation());
  return (
    <section class="card" aria-labelledby="audit-reconciliation">
      <header class="card__head">
        <h2 id="audit-reconciliation">{t("audit.reconcile_title")}</h2>
        <Button
          disabled={week.kind === "loading"}
          onClick={() => void reload()}
        >
          {t("audit.reconcile_again")}
        </Button>
      </header>
      <Loaded resource={week} reload={() => void reload()}>
        {(value) => (
          <>
            <p class="caption">
              {t("audit.reconcile_caption", {
                from: dateTime(value.from, locale),
                until: dateTime(value.until, locale),
              })}
            </p>
            <div class="tiles tiles--status">
              <Matched week={value} />
            </div>
            <Missing week={value} />
          </>
        )}
      </Loaded>
    </section>
  );
}

export function Audit() {
  const { services, t, label, locale } = useAdmin();
  const { permissions } = useSession();
  const everyone = permissions.includes("read_all_audit");
  const [choices, setChoices] = useState<Choices>(NO_FILTER);
  const [page, reload] = useResource(() => services.api.audit(query(choices)));
  const [older, setOlder] = useState<{
    events: AuditEventView[];
    next: string | null;
  }>();
  const more = useTask();
  const applied = useRef(choices);

  useEffect(() => {
    if (applied.current === choices) return;
    applied.current = choices;
    setOlder(undefined);
    void reload();
  }, [choices]);

  const choose = (name: keyof Choices) => (value: string) =>
    setChoices({ ...choices, [name]: value });
  const events = [...(page.value?.events ?? []), ...(older?.events ?? [])];
  const next = older ? older.next : (page.value?.next_before ?? null);

  async function loadOlder() {
    if (!next) return;
    const requested = choices;
    const result = await services.api.audit({
      ...query(requested),
      before: next,
    });
    // A filter changed while this was on its way; its rows no longer belong here.
    if (applied.current !== requested) return;
    setOlder({
      events: [...(older?.events ?? []), ...result.events],
      next: result.next_before,
    });
  }

  return (
    <PageLayout
      title={t("audit.title")}
      caption={t(everyone ? "audit.caption_all" : "audit.caption_own", {
        zone: zoneName(),
      })}
    >
      {everyone && <Reconciliation />}
      <form
        class="filters"
        aria-label={t("audit.filters")}
        onSubmit={(event) => event.preventDefault()}
      >
        {everyone && (
          <OperatorFilter
            value={choices.operator}
            onChange={choose("operator")}
          />
        )}
        <Field label={t("audit.action")}>
          {(control) => (
            <select
              {...control}
              value={choices.action}
              onChange={(event) => choose("action")(event.currentTarget.value)}
            >
              <option value="">{t("audit.any")}</option>
              {AUDIT_ACTIONS.map((action) => (
                <option key={action} value={action}>
                  {t(`action.${action}`)}
                </option>
              ))}
            </select>
          )}
        </Field>
        <Field label={t("audit.outcome")}>
          {(control) => (
            <select
              {...control}
              value={choices.outcome}
              onChange={(event) => choose("outcome")(event.currentTarget.value)}
            >
              <option value="">{t("audit.any")}</option>
              {OUTCOMES.map((outcome) => (
                <option key={outcome} value={outcome}>
                  {t(`outcome.${outcome}`)}
                </option>
              ))}
            </select>
          )}
        </Field>
        <Field label={t("audit.from")}>
          {(control) => (
            <input
              {...control}
              type="date"
              value={choices.from}
              max={choices.until || undefined}
              onChange={(event) => choose("from")(event.currentTarget.value)}
            />
          )}
        </Field>
        <Field label={t("audit.until")}>
          {(control) => (
            <input
              {...control}
              type="date"
              value={choices.until}
              min={choices.from || undefined}
              onChange={(event) => choose("until")(event.currentTarget.value)}
            />
          )}
        </Field>
        <Button variant="text" onClick={() => setChoices({ ...NO_FILTER })}>
          {t("audit.reset")}
        </Button>
      </form>
      <section class="card" aria-label={t("audit.title")}>
        <ResourceState resource={page} reload={() => void reload()} />
        {page.kind === "ready" && events.length === 0 && (
          <output class="resource-state caption">{t("audit.empty")}</output>
        )}
        {events.length > 0 && page.kind !== "failed" && (
          <TableScroll label={t("audit.title")} busy={page.kind === "loading"}>
            <thead>
              <tr>
                <th scope="col">{t("audit.time")}</th>
                <th scope="col">{t("audit.operator")}</th>
                <th scope="col">{t("audit.action")}</th>
                <th scope="col">{t("audit.target")}</th>
                <th scope="col">{t("audit.outcome")}</th>
              </tr>
            </thead>
            <tbody>
              {events.map((event) => (
                <tr key={event.id}>
                  <td class="mono">{dateTime(event.occurred_at, locale)}</td>
                  <td>
                    {event.operator_name ?? (
                      <span class="caption">{t("audit.anonymous")}</span>
                    )}
                  </td>
                  <td>
                    {label("action", event.action)}
                    <span class="mono caption table__id">{event.action}</span>
                  </td>
                  <td>
                    {event.target_kind && event.target_ref ? (
                      <>
                        {label("target", event.target_kind)}{" "}
                        <span class="mono caption" title={event.target_ref}>
                          {event.target_kind === "permission"
                            ? event.target_ref
                            : event.target_ref.slice(0, 8)}
                        </span>
                      </>
                    ) : (
                      <span class="caption">—</span>
                    )}
                  </td>
                  <td>
                    <OutcomeText outcome={event.outcome} />
                    <Detail event={event} />
                  </td>
                </tr>
              ))}
            </tbody>
          </TableScroll>
        )}
        {events.length > 0 && page.kind !== "failed" && (
          <div class="card__foot">
            <output class="caption">
              {t("audit.shown", { count: events.length })}
            </output>
            {more.problem && <Notice tone="danger">{more.problem}</Notice>}
            {next && (
              <Button
                disabled={more.busy || page.kind === "loading"}
                onClick={() => void more.run(loadOlder)}
              >
                {t("audit.more")}
              </Button>
            )}
          </div>
        )}
      </section>
    </PageLayout>
  );
}
