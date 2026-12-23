import type {
  CommandResult,
  DailyDay,
  DailyRecord,
} from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { playerPath } from "../routes";
import { count, NO_VALUE, recordTime } from "../services/format";
import { ACTION_REASONS, REVERSAL_REASONS } from "../services/sanctions";
import { dateTime } from "../services/time";
import { AppLink } from "../ui/atoms/AppLink";
import { Button } from "../ui/atoms/Button";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin, useSession } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { CommandDialog } from "../ui/organisms/CommandDialog";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";

function RecordDialog({
  record,
  day,
  onClose,
  onDone,
}: {
  record: DailyRecord;
  day: DailyDay;
  onClose(): void;
  onDone(result: CommandResult): void;
}) {
  const { t, locale } = useAdmin();
  const name = record.nickname;
  const facts: [string, string][] = [
    [t("player.nickname"), name],
    [t("daily.time"), recordTime(record.elapsed_ms)],
    [t("daily.completed_at"), dateTime(record.completed_at, locale)],
  ];
  const shared = { facts, reauth: false, onClose, onDone };
  return record.invalidated ? (
    <CommandDialog
      {...shared}
      title={t("daily.restore_title", { name, day: day.day })}
      caption={t("daily.restore_caption")}
      confirm={t("daily.restore")}
      reasons={REVERSAL_REASONS}
      reasonLabel={t("daily.restore_reason")}
      reasonPrefix="reversal_reason"
      command={(reason) => ({
        kind: "daily_restore",
        completion_id: record.completion_id,
        reason,
      })}
    />
  ) : (
    <CommandDialog
      {...shared}
      title={t("daily.invalidate_title", { name, day: day.day })}
      caption={t("daily.invalidate_caption")}
      confirm={t("daily.invalidate")}
      reasons={ACTION_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="action_reason"
      command={(reason) => ({
        kind: "daily_invalidate",
        completion_id: record.completion_id,
        reason,
      })}
    />
  );
}

/**
 * The time ranking of one day. An invalidated record stays listed, without a rank, so it can
 * be restored; players do not see it.
 */
function Records({ day }: { day: DailyDay }) {
  const { services, t, locale } = useAdmin();
  const { permissions } = useSession();
  const manage = permissions.includes("issue_sanctions");
  const [records, reload] = useResource(() =>
    services.api.dailyRecords(day.daily_id),
  );
  const [open, setOpen] = useState<DailyRecord>();
  const [done, setDone] = useState<CommandResult>();
  let rank = 0;
  return (
    <section class="card" aria-labelledby="daily-records">
      <header class="card__head">
        <h2 id="daily-records">{t("daily.records", { day: day.day })}</h2>
        <span class="caption">{t("daily.records_caption")}</span>
      </header>
      {done && (
        <Notice tone={done === "applied" ? "success" : "warning"}>
          {t(`command.done_${done}`)}
        </Notice>
      )}
      {open && (
        <RecordDialog
          record={open}
          day={day}
          onClose={() => setOpen(undefined)}
          onDone={(result) => {
            setOpen(undefined);
            setDone(result);
            void reload();
          }}
        />
      )}
      <Loaded resource={records} reload={() => void reload()}>
        {(value) =>
          value.length === 0 ? (
            <p class="resource-state caption">{t("daily.no_records")}</p>
          ) : (
            <TableScroll label={t("daily.records", { day: day.day })}>
              <thead>
                <tr>
                  <th scope="col">{t("daily.rank")}</th>
                  <th scope="col">{t("player.nickname")}</th>
                  <th scope="col">{t("daily.time")}</th>
                  <th scope="col">{t("daily.mistakes")}</th>
                  <th scope="col">{t("daily.completed_at")}</th>
                  <th scope="col">{t("daily.state")}</th>
                  {manage && (
                    <th scope="col">
                      <span class="visually-hidden">{t("daily.actions")}</span>
                    </th>
                  )}
                </tr>
              </thead>
              <tbody>
                {value.map((record) => (
                  <tr key={record.completion_id}>
                    <th scope="row" class="mono">
                      {record.invalidated ? NO_VALUE : ++rank}
                    </th>
                    <td>
                      <AppLink href={playerPath(record.account_id)}>
                        {record.nickname}
                      </AppLink>
                    </td>
                    <td class="mono">{recordTime(record.elapsed_ms)}</td>
                    <td class="mono">{count(record.mistakes, locale)}</td>
                    <td class="mono">
                      {dateTime(record.completed_at, locale)}
                    </td>
                    <td>
                      <span
                        class={`record-state ${record.invalidated ? "record-state--out" : ""}`}
                      >
                        {t(
                          record.invalidated
                            ? "daily.invalidated"
                            : "daily.counted",
                        )}
                      </span>
                    </td>
                    {manage && (
                      <td>
                        <Button
                          variant="text"
                          aria-label={t(
                            record.invalidated
                              ? "daily.restore_label"
                              : "daily.invalidate_label",
                            { name: record.nickname },
                          )}
                          onClick={() => {
                            setDone(undefined);
                            setOpen(record);
                          }}
                        >
                          {t(
                            record.invalidated
                              ? "daily.restore"
                              : "daily.invalidate",
                          )}
                        </Button>
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
            </TableScroll>
          )
        }
      </Loaded>
    </section>
  );
}

export function Dailies() {
  const { services, t, locale } = useAdmin();
  const [days, reload] = useResource(() => services.api.dailies());
  const [chosen, setChosen] = useState<DailyDay>();
  return (
    <PageLayout title={t("daily.title")} caption={t("daily.caption")}>
      <div class="stack">
        <section class="card" aria-label={t("daily.days")}>
          <Loaded resource={days} reload={() => void reload()}>
            {(value) =>
              value.length === 0 ? (
                <p class="resource-state caption">{t("daily.no_days")}</p>
              ) : (
                <TableScroll label={t("daily.days")}>
                  <thead>
                    <tr>
                      <th scope="col">{t("daily.day")}</th>
                      <th scope="col">{t("daily.completions")}</th>
                      <th scope="col">{t("daily.timed")}</th>
                      <th scope="col">
                        <span class="visually-hidden">{t("daily.open")}</span>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {value.map((day) => (
                      <tr
                        key={day.daily_id}
                        aria-current={
                          chosen?.daily_id === day.daily_id ? "true" : undefined
                        }
                      >
                        <th scope="row" class="mono" title={day.daily_id}>
                          {day.day}
                        </th>
                        <td class="mono">{count(day.completions, locale)}</td>
                        <td class="mono">{count(day.timed, locale)}</td>
                        <td>
                          <Button
                            variant="text"
                            aria-label={t("daily.open_day", { day: day.day })}
                            onClick={() => setChosen(day)}
                          >
                            {t("daily.open")}
                          </Button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </TableScroll>
              )
            }
          </Loaded>
        </section>
        {chosen && <Records key={chosen.daily_id} day={chosen} />}
      </div>
    </PageLayout>
  );
}
