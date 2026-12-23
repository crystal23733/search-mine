import type {
  CommandResult,
  LiveStatus,
  WindowView,
} from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { count, NO_VALUE } from "../services/format";
import {
  emptyDraft,
  fromLocalInput,
  MAINTENANCE_LONGEST,
  MAINTENANCE_SHORTEST,
  noticeTexts,
  SERVICE_REASONS,
} from "../services/notices";
import { dateTime } from "../services/time";
import { Button } from "../ui/atoms/Button";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin, useSession } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { Observed } from "../ui/molecules/Observed";
import { TableScroll } from "../ui/molecules/TableScroll";
import { Tile } from "../ui/molecules/Tile";
import { CommandDialog } from "../ui/organisms/CommandDialog";
import {
  NoticeEditor,
  type Start,
  startSeconds,
  TimeFields,
} from "../ui/organisms/NoticeEditor";
import { PageLayout } from "../ui/templates/PageLayout";
import { useRefresh, useResource } from "../ui/useResource";

interface Outcome {
  onClose(): void;
  onDone(result: CommandResult): void;
}

/**
 * A window and the notice players read about it. Starting now takes the server's time at the
 * first attempt and keeps it, so sending the same request again stays the same command.
 */
function ScheduleDialog(outcome: Outcome) {
  const { services, t } = useAdmin();
  const [windowId] = useState(() => crypto.randomUUID());
  const [start, setStart] = useState<Start>({ now: false, value: "" });
  const [frozen, setFrozen] = useState<number>();
  const [end, setEnd] = useState("");
  const [draft, setDraft] = useState(emptyDraft);
  const texts = noticeTexts(draft);
  const starts = startSeconds(start, frozen ?? services.session.now());
  const ends = fromLocalInput(end);
  const length =
    starts !== undefined && ends !== undefined ? ends - starts : undefined;
  const fits =
    length !== undefined &&
    length >= MAINTENANCE_SHORTEST &&
    length <= MAINTENANCE_LONGEST;
  return (
    <CommandDialog
      {...outcome}
      title={t("maintenance.schedule_title")}
      caption={t("maintenance.schedule_caption")}
      confirm={t("maintenance.schedule")}
      reasons={SERVICE_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="service_reason"
      reauth
      complete={texts !== undefined && fits}
      command={(reason) => {
        if (start.now && frozen === undefined) setFrozen(starts);
        return {
          kind: "maintenance_schedule",
          window_id: windowId,
          starts_at: starts!,
          ends_at: ends!,
          texts: texts!,
          reason,
        };
      }}
    >
      <TimeFields
        start={start}
        end={end}
        onStart={(next) => {
          setFrozen(undefined);
          setStart(next);
        }}
        onEnd={setEnd}
        problem={
          length !== undefined && !fits ? t("time.maintenance_span") : undefined
        }
      />
      <NoticeEditor draft={draft} onChange={setDraft} />
    </CommandDialog>
  );
}

function CloseDialog({ slot, ...outcome }: { slot: WindowView } & Outcome) {
  const { t, locale } = useAdmin();
  const cancel = slot.state === "scheduled";
  return (
    <CommandDialog
      {...outcome}
      tone={cancel ? "default" : "danger"}
      title={t(cancel ? "maintenance.cancel_title" : "maintenance.end_title")}
      caption={t(
        cancel ? "maintenance.cancel_caption" : "maintenance.end_caption",
      )}
      facts={[
        [t("maintenance.starts"), dateTime(slot.starts_at, locale)],
        [t("maintenance.ends"), dateTime(slot.ends_at, locale)],
      ]}
      confirm={t(
        cancel ? "maintenance.cancel_confirm" : "maintenance.end_confirm",
      )}
      reasons={SERVICE_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="service_reason"
      reauth
      command={(reason) =>
        cancel
          ? { kind: "maintenance_cancel", window_id: slot.id, reason }
          : { kind: "maintenance_end_now", window_id: slot.id, reason }
      }
    />
  );
}

/** Whether new games may start, and how many are still being played. */
function Status({ live }: { live: LiveStatus }) {
  const { t, locale } = useAdmin();
  const snapshot = live.snapshot;
  return (
    <section class="tiles tiles--status" aria-label={t("maintenance.status")}>
      <Tile
        label={t("dashboard.admission")}
        value={snapshot ? t(`admission.${snapshot.admission}`) : NO_VALUE}
        detail={snapshot ? undefined : t("live.missing")}
        tone={snapshot && snapshot.admission !== "open" ? "warning" : undefined}
      />
      <Tile
        label={t("maintenance.matches")}
        value={
          snapshot
            ? count(
                snapshot.duel_matches +
                  snapshot.bot_matches +
                  snapshot.race_matches,
                locale,
              )
            : NO_VALUE
        }
        detail={snapshot ? t("maintenance.matches_detail") : t("live.missing")}
      />
    </section>
  );
}

export function Maintenance() {
  const { services, t, label, locale } = useAdmin();
  const { permissions } = useSession();
  const manage = permissions.includes("manage_service");
  const [view, reload] = useResource((background) =>
    services.api.service(background),
  );
  useRefresh(reload);
  const [open, setOpen] = useState<"new" | WindowView>();
  const [done, setDone] = useState<CommandResult>();
  const outcome: Outcome = {
    onClose: () => setOpen(undefined),
    onDone: (result) => {
      setOpen(undefined);
      setDone(result);
      void reload();
    },
  };
  return (
    <PageLayout
      title={t("maintenance.title")}
      caption={t("maintenance.caption")}
      action={
        <>
          {view.value && <Observed live={view.value.live} />}
          {manage && (
            <Button
              variant="primary"
              onClick={() => {
                setDone(undefined);
                setOpen("new");
              }}
            >
              {t("maintenance.schedule")}
            </Button>
          )}
        </>
      }
    >
      {done && (
        <Notice tone={done === "applied" ? "success" : "warning"}>
          {t(`command.done_${done}`)}
        </Notice>
      )}
      {open === "new" && <ScheduleDialog {...outcome} />}
      {open && open !== "new" && <CloseDialog slot={open} {...outcome} />}
      <Loaded resource={view} reload={() => void reload()}>
        {(value) => (
          <div class="stack">
            <Status live={value.live} />
            <section class="card">
              {value.windows.length === 0 ? (
                <p class="resource-state caption">{t("maintenance.empty")}</p>
              ) : (
                <TableScroll label={t("maintenance.windows")}>
                  <thead>
                    <tr>
                      <th scope="col">{t("maintenance.state")}</th>
                      <th scope="col">{t("maintenance.starts")}</th>
                      <th scope="col">{t("maintenance.ends")}</th>
                      <th scope="col">{t("command.reason")}</th>
                      <th scope="col">{t("maintenance.created_by")}</th>
                      {manage && (
                        <th scope="col">
                          <span class="visually-hidden">
                            {t("notice.actions")}
                          </span>
                        </th>
                      )}
                    </tr>
                  </thead>
                  <tbody>
                    {value.windows.map((slot) => {
                      const time = dateTime(slot.starts_at, locale);
                      return (
                        <tr key={slot.id}>
                          <th scope="row">
                            <span
                              class={`service-state service-state--${slot.state}`}
                            >
                              {label("window_state", slot.state)}
                            </span>
                            {slot.ended_early && (
                              <span class="caption cell-line">
                                {t("maintenance.ended_early")}
                              </span>
                            )}
                          </th>
                          <td class="mono">{time}</td>
                          <td class="mono">{dateTime(slot.ends_at, locale)}</td>
                          <td>
                            <span class="cell-line">
                              {label("service_reason", slot.reason)}
                            </span>
                            {slot.close_reason && (
                              <span class="caption cell-line">
                                {t("maintenance.closed_for", {
                                  reason: label(
                                    "service_reason",
                                    slot.close_reason,
                                  ),
                                })}
                              </span>
                            )}
                          </td>
                          <td>
                            <span class="cell-line">
                              {slot.created_by ?? t("notice.removed_operator")}
                            </span>
                            {slot.closed_by && (
                              <span class="caption cell-line">
                                {t("maintenance.closed_by", {
                                  name: slot.closed_by,
                                })}
                              </span>
                            )}
                          </td>
                          {manage && (
                            <td>
                              {slot.state === "scheduled" && (
                                <Button
                                  variant="text"
                                  aria-label={t("maintenance.cancel_label", {
                                    time,
                                  })}
                                  onClick={() => {
                                    setDone(undefined);
                                    setOpen(slot);
                                  }}
                                >
                                  {t("maintenance.cancel")}
                                </Button>
                              )}
                              {slot.state === "active" && (
                                <Button
                                  variant="danger-outline"
                                  aria-label={t("maintenance.end_label", {
                                    time,
                                  })}
                                  onClick={() => {
                                    setDone(undefined);
                                    setOpen(slot);
                                  }}
                                >
                                  {t("maintenance.end")}
                                </Button>
                              )}
                            </td>
                          )}
                        </tr>
                      );
                    })}
                  </tbody>
                </TableScroll>
              )}
            </section>
          </div>
        )}
      </Loaded>
    </PageLayout>
  );
}
