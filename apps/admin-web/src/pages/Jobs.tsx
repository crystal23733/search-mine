import type { JobRunView, JobStatus, RunOutcome } from "@liar/admin-protocol";
import { dateTime, zoneName } from "../services/time";
import { useAdmin } from "../ui/context";
import { type Fact, Facts } from "../ui/molecules/Facts";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";

/** The newer of the last success and the last failure. */
export function latestRun(status: JobStatus): JobRunView | null {
  const runs = [status.last_succeeded, status.last_failed].filter(
    (run): run is JobRunView => run !== null,
  );
  return runs.sort((a, b) => b.finished_at - a.finished_at)[0] ?? null;
}

export function JobState({ outcome }: { outcome: RunOutcome }) {
  const { t } = useAdmin();
  return (
    <span class={`job-state job-state--${outcome}`}>
      <span class="job-state__mark" aria-hidden="true" />
      {t(`run.${outcome}`)}
    </span>
  );
}

function Run({ run }: { run: JobRunView }) {
  const { locale } = useAdmin();
  return (
    <>
      <span class="mono">{dateTime(run.finished_at, locale)}</span>
      {" · "}
      <code>{run.result_code}</code>
    </>
  );
}

function Job({ status }: { status: JobStatus }) {
  const { t, label, locale } = useAdmin();
  const id = `job-${status.job}`;
  const facts: Fact[] = [];
  if (status.last_succeeded)
    facts.push([t("jobs.last_succeeded"), <Run run={status.last_succeeded} />]);
  if (status.last_failed)
    facts.push([t("jobs.last_failed"), <Run run={status.last_failed} />]);
  return (
    <section class="card" aria-labelledby={id}>
      <header class="card__head">
        <h2 id={id}>{label("job", status.job)}</h2>
        {latestRun(status) && <JobState outcome={latestRun(status)!.outcome} />}
      </header>
      {status.recent.length === 0 ? (
        <p class="caption">{t("jobs.never")}</p>
      ) : (
        <>
          <Facts items={facts} />
          <TableScroll
            label={t("jobs.recent", { job: label("job", status.job) })}
          >
            <thead>
              <tr>
                <th scope="col">{t("jobs.step")}</th>
                <th scope="col">{t("jobs.outcome")}</th>
                <th scope="col">{t("jobs.code")}</th>
                <th scope="col">{t("jobs.started")}</th>
                <th scope="col">{t("jobs.finished")}</th>
              </tr>
            </thead>
            <tbody>
              {status.recent.map((run) => (
                <tr key={`${run.step}-${run.finished_at}-${run.started_at}`}>
                  <td>
                    <span class="mono">{run.step}</span>
                  </td>
                  <td>
                    <JobState outcome={run.outcome} />
                  </td>
                  <td class="mono">{run.result_code}</td>
                  <td class="mono">{dateTime(run.started_at, locale)}</td>
                  <td class="mono">{dateTime(run.finished_at, locale)}</td>
                </tr>
              ))}
            </tbody>
          </TableScroll>
        </>
      )}
    </section>
  );
}

export function Jobs() {
  const { services, t } = useAdmin();
  const [jobs, reload] = useResource(() => services.api.jobs());
  return (
    <PageLayout
      title={t("jobs.title")}
      caption={t("jobs.caption", { zone: zoneName() })}
    >
      <Loaded resource={jobs} reload={() => void reload()}>
        {(view) => (
          <div class="stack">
            {view.jobs.map((status) => (
              <Job key={status.job} status={status} />
            ))}
          </div>
        )}
      </Loaded>
    </PageLayout>
  );
}
