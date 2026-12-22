import type { DailyDay } from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { playerPath } from "../routes";
import { count, recordTime } from "../services/format";
import { dateTime } from "../services/time";
import { AppLink } from "../ui/atoms/AppLink";
import { Button } from "../ui/atoms/Button";
import { useAdmin } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";

/** The public time ranking of one day, as players see it. */
function Records({ day }: { day: DailyDay }) {
  const { services, t, locale } = useAdmin();
  const [records, reload] = useResource(() =>
    services.api.dailyRecords(day.daily_id),
  );
  return (
    <section class="card" aria-labelledby="daily-records">
      <header class="card__head">
        <h2 id="daily-records">{t("daily.records", { day: day.day })}</h2>
        <span class="caption">{t("daily.records_caption")}</span>
      </header>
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
                </tr>
              </thead>
              <tbody>
                {value.map((record, index) => (
                  <tr key={record.completion_id}>
                    <th scope="row" class="mono">
                      {index + 1}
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
