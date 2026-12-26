import type {
  DashboardView,
  JobStatus,
  LiveSnapshot,
  ReportSummary,
  ReturnMetric,
  ServiceSummary,
  WeeklyMetric,
} from "@liar/admin-protocol";
import type { ComponentChildren } from "preact";
import { count, NO_VALUE, percent } from "../services/format";
import { dateTime } from "../services/time";
import { AppLink } from "../ui/atoms/AppLink";
import { useAdmin } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { Observed } from "../ui/molecules/Observed";
import { TableScroll } from "../ui/molecules/TableScroll";
import { Tile } from "../ui/molecules/Tile";
import { PageLayout } from "../ui/templates/PageLayout";
import { useRefresh, useResource } from "../ui/useResource";
import { JobState, latestRun } from "./Jobs";

/** ADR0068: an unfinished figure not computed for this long is called stale. */
const STALE_AFTER = 30 * 60;

function LiveTiles({ snapshot }: { snapshot: LiveSnapshot | null }) {
  const { t, locale } = useAdmin();
  const missing = (label: string) => (
    <Tile label={label} value={NO_VALUE} detail={t("live.missing")} />
  );
  if (!snapshot)
    return (
      <>
        {missing(t("dashboard.matches"))}
        {missing(t("dashboard.connections"))}
        {missing(t("dashboard.queued"))}
        {missing(t("dashboard.rooms"))}
        {missing(t("dashboard.boards"))}
      </>
    );
  const n = (value: number) => count(value, locale);
  const s = snapshot;
  return (
    <>
      <Tile
        label={t("dashboard.matches")}
        value={n(s.duel_matches + s.bot_matches + s.race_matches)}
        detail={t("dashboard.matches_detail", {
          duel: n(s.duel_matches),
          bot: n(s.bot_matches),
          race: n(s.race_matches),
          preparing: n(s.preparing_races),
        })}
      />
      <Tile
        label={t("dashboard.connections")}
        value={
          <>
            {n(s.connections)}
            <small> / {n(s.connection_limit)}</small>
          </>
        }
        detail={t("dashboard.connections_detail")}
      />
      <Tile
        label={t("dashboard.queued")}
        value={n(s.queued)}
        detail={t("dashboard.queued_detail", { rooms: n(s.invite_rooms) })}
      />
      <Tile
        label={t("dashboard.rooms")}
        value={n(s.waiting_rooms + s.playing_rooms)}
        detail={t("dashboard.rooms_detail", {
          waiting: n(s.waiting_rooms),
          playing: n(s.playing_rooms),
        })}
      />
      <Tile
        label={t("dashboard.boards")}
        value={percent(s.ready_boards, s.board_limit)}
        detail={t("dashboard.boards_detail", {
          ready: n(s.ready_boards),
          limit: n(s.board_limit),
        })}
        tone={s.ready_boards === 0 ? "warning" : undefined}
      />
    </>
  );
}

function StatusTiles({ view }: { view: DashboardView }) {
  const { t } = useAdmin();
  const snapshot = view.live.snapshot;
  return (
    <section class="tiles tiles--status" aria-label={t("dashboard.status")}>
      <Tile
        label={t("dashboard.readiness")}
        value={
          snapshot
            ? t(snapshot.ready ? "dashboard.ready" : "dashboard.not_ready")
            : NO_VALUE
        }
        detail={snapshot ? undefined : t("live.missing")}
        tone={snapshot ? (snapshot.ready ? "good" : "danger") : undefined}
      />
      <Tile
        label={t("dashboard.admission")}
        value={snapshot ? t(`admission.${snapshot.admission}`) : NO_VALUE}
        detail={snapshot ? undefined : t("live.missing")}
        tone={
          snapshot?.admission === "draining" || snapshot?.admission === "paused"
            ? "warning"
            : undefined
        }
      />
      <Tile
        label={t("dashboard.recovery")}
        value={t(`recovery.${view.recovery}`)}
        tone={view.recovery === "active" ? "good" : "warning"}
      />
    </section>
  );
}

function Activity({ view }: { view: DashboardView }) {
  const { t, locale } = useAdmin();
  const activity = view.activity;
  return (
    <Tile
      label={t("dashboard.completed")}
      value={activity ? count(activity.completed_matches, locale) : NO_VALUE}
      detail={
        activity
          ? t("dashboard.completed_detail", {
              stopped: count(activity.stopped_matches, locale),
              accounts: count(activity.new_accounts, locale),
            })
          : t("dashboard.activity_closed")
      }
    />
  );
}

/** The whole figure opens its page; the figure keeps its own name inside the link. */
function LinkedTile({
  href,
  children,
}: {
  href: string;
  children: ComponentChildren;
}) {
  return (
    <AppLink href={href} class="tile-link">
      {children}
    </AppLink>
  );
}

function Maintenance({ service }: { service: ServiceSummary }) {
  const { t, locale } = useAdmin();
  const label = t("dashboard.maintenance");
  const { active_window: active, next_window: next } = service;
  if (active)
    return (
      <Tile
        label={label}
        value={t("dashboard.maintenance_active")}
        detail={t("dashboard.maintenance_ends", {
          time: dateTime(active.ends_at, locale),
        })}
        tone="warning"
      />
    );
  if (next)
    return (
      <Tile
        label={label}
        value={t("dashboard.maintenance_next")}
        detail={t("dashboard.maintenance_starts", {
          time: dateTime(next.starts_at, locale),
        })}
      />
    );
  return <Tile label={label} value={t("dashboard.maintenance_none")} />;
}

function Switches({ service }: { service: ServiceSummary }) {
  const { t, label, locale } = useAdmin();
  const off = service.disabled_switches;
  if (off.length === 0)
    return (
      <Tile
        label={t("dashboard.switches")}
        value={t("dashboard.switches_on")}
      />
    );
  return (
    <Tile
      label={t("dashboard.switches")}
      value={t("dashboard.switches_off", { count: count(off.length, locale) })}
      detail={off.map((key) => label("switch_key", key)).join(" · ")}
      tone="warning"
    />
  );
}

/** Null during a recovery: the queue is player data, and an empty one would read as none open. */
function OpenReports({ reports }: { reports: ReportSummary | null }) {
  const { t, locale } = useAdmin();
  if (!reports)
    return (
      <Tile
        label={t("dashboard.reports")}
        value={NO_VALUE}
        detail={t("dashboard.activity_closed")}
      />
    );
  return (
    <Tile
      label={t("dashboard.reports")}
      value={count(reports.open, locale)}
      detail={t("dashboard.reports_overdue", {
        count: count(reports.overdue, locale),
      })}
      tone={reports.overdue > 0 ? "danger" : undefined}
    />
  );
}

function Operations({ view }: { view: DashboardView }) {
  const { t, locale } = useAdmin();
  const { service } = view;
  return (
    <section class="card" aria-labelledby="dashboard-operations">
      <header class="card__head">
        <h2 id="dashboard-operations">{t("dashboard.operations")}</h2>
        <span class="caption">{t("dashboard.operations_caption")}</span>
      </header>
      <div class="tiles tiles--status">
        <LinkedTile href="/maintenance">
          <Maintenance service={service} />
        </LinkedTile>
        <LinkedTile href="/notices">
          <Tile
            label={t("dashboard.notices")}
            value={t("dashboard.notices_value", {
              showing: count(service.showing_notices, locale),
              scheduled: count(service.scheduled_notices, locale),
            })}
          />
        </LinkedTile>
        <LinkedTile href="/switches">
          <Switches service={service} />
        </LinkedTile>
        <LinkedTile href="/reports">
          <OpenReports reports={view.reports} />
        </LinkedTile>
      </div>
    </section>
  );
}

function freshness(
  metric: { complete: boolean; computed_at: number },
  now: number,
  t: ReturnType<typeof useAdmin>["t"],
): string {
  if (metric.complete) return t("metric.complete");
  return now - metric.computed_at > STALE_AFTER
    ? t("metric.stale")
    : t("metric.incomplete");
}

function Weekly({ weeks, now }: { weeks: WeeklyMetric[]; now: number }) {
  const { t, locale } = useAdmin();
  if (weeks.length === 0) return <p class="caption">{t("metric.no_weeks")}</p>;
  const n = (value: number) => count(value, locale);
  return (
    <TableScroll label={t("metric.weekly")}>
      <thead>
        <tr>
          <th scope="col">{t("metric.week")}</th>
          <th scope="col">{t("metric.participants")}</th>
          <th scope="col">{t("metric.repeat")}</th>
          <th scope="col">{t("metric.human_bot")}</th>
          <th scope="col">{t("metric.state")}</th>
        </tr>
      </thead>
      <tbody>
        {weeks.map((week) => (
          <tr key={week.week}>
            <th scope="row" class="mono">
              {week.week}
            </th>
            <td class="mono">{n(week.participants)}</td>
            <td class="mono">{n(week.repeat_accounts)}</td>
            <td class="mono">
              {n(week.human_participations)} / {n(week.bot_participations)}
            </td>
            <td title={dateTime(week.computed_at, locale)}>
              {freshness(week, now, t)}
            </td>
          </tr>
        ))}
      </tbody>
    </TableScroll>
  );
}

function Returning({
  metric,
  now,
}: {
  metric: ReturnMetric | null;
  now: number;
}) {
  const { t, locale } = useAdmin();
  if (!metric) return <p class="caption">{t("metric.no_returning")}</p>;
  return (
    <div class="metric">
      <strong class="metric__value">
        {metric.retained === null
          ? t("metric.counting")
          : percent(metric.retained, metric.sample_size)}
      </strong>
      <span class="caption">
        {t("metric.returning_detail", {
          cohort: metric.cohort,
          sample: count(metric.sample_size, locale),
          state: freshness(metric, now, t),
        })}
      </span>
      <span class="caption">
        {t("metric.computed", { time: dateTime(metric.computed_at, locale) })}
      </span>
    </div>
  );
}

function Metrics({ view }: { view: DashboardView }) {
  const { t } = useAdmin();
  return (
    <section class="card" aria-labelledby="dashboard-metrics">
      <header class="card__head">
        <h2 id="dashboard-metrics">{t("metric.title")}</h2>
        <span class="caption">{t("metric.caption")}</span>
      </header>
      <h3>{t("metric.weekly")}</h3>
      <Weekly weeks={view.weekly} now={view.now} />
      <h3>{t("metric.returning")}</h3>
      <Returning metric={view.returning} now={view.now} />
    </section>
  );
}

function JobsSummary() {
  const { services, t, label, locale } = useAdmin();
  const [jobs, reload] = useResource(() => services.api.jobs());
  return (
    <section class="card" aria-labelledby="dashboard-jobs">
      <header class="card__head">
        <h2 id="dashboard-jobs">{t("jobs.title")}</h2>
        <AppLink href="/jobs" class="card__link">
          {t("dashboard.all_jobs")}
        </AppLink>
      </header>
      <Loaded resource={jobs} reload={() => void reload()}>
        {(view) => (
          <TableScroll label={t("jobs.title")}>
            <thead>
              <tr>
                <th scope="col">{t("jobs.job")}</th>
                <th scope="col">{t("jobs.outcome")}</th>
                <th scope="col">{t("jobs.code")}</th>
                <th scope="col">{t("jobs.finished")}</th>
              </tr>
            </thead>
            <tbody>
              {view.jobs.map((status: JobStatus) => {
                const last = latestRun(status);
                return (
                  <tr key={status.job}>
                    <th scope="row">{label("job", status.job)}</th>
                    {last ? (
                      <>
                        <td>
                          <JobState outcome={last.outcome} />
                        </td>
                        <td class="mono">{last.result_code}</td>
                        <td class="mono">
                          {dateTime(last.finished_at, locale)}
                        </td>
                      </>
                    ) : (
                      <td colSpan={3} class="caption">
                        {t("jobs.never_short")}
                      </td>
                    )}
                  </tr>
                );
              })}
            </tbody>
          </TableScroll>
        )}
      </Loaded>
    </section>
  );
}

export function Dashboard() {
  const { services, t } = useAdmin();
  const [view, reload] = useResource((background) =>
    services.api.dashboard(background),
  );
  useRefresh(reload);
  return (
    <PageLayout
      title={t("dashboard.title")}
      caption={t("dashboard.caption")}
      action={view.value && <Observed live={view.value.live} />}
    >
      <Loaded resource={view} reload={() => void reload()}>
        {(value) => (
          <>
            <StatusTiles view={value} />
            <section class="tiles" aria-label={t("dashboard.live")}>
              <LiveTiles snapshot={value.live.snapshot} />
              <Activity view={value} />
            </section>
            <Operations view={value} />
            <div class="columns">
              <Metrics view={value} />
              <JobsSummary />
            </div>
          </>
        )}
      </Loaded>
    </PageLayout>
  );
}
