-- How the scheduled jobs ended, for operators. Codes only: no path, key, size, count or person.
CREATE TABLE ops_job_runs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    job text NOT NULL CHECK (job IN ('backup', 'ledger', 'retention', 'metrics')),
    step text NOT NULL CHECK (step ~ '^[a-z][a-z_]*$' AND octet_length(step) <= 48),
    outcome text NOT NULL CHECK (outcome IN ('succeeded', 'failed')),
    result_code text NOT NULL CHECK (result_code ~ '^[a-z][a-z_]*$' AND octet_length(result_code) <= 48),
    started_at timestamptz NOT NULL,
    finished_at timestamptz NOT NULL,
    CHECK (finished_at >= started_at AND finished_at - started_at <= interval '1 day')
);
CREATE INDEX ops_job_runs_recent ON ops_job_runs (job, finished_at DESC);
CREATE INDEX ops_job_runs_expiry ON ops_job_runs (finished_at);

-- Same rule as the earlier views: fixed names belong to the deployed schema only.
DO $views$
BEGIN
IF current_schema() <> 'public' THEN
    RETURN;
END IF;

-- Kept 90 days; older rows wait for the next recording to remove them and are already hidden.
CREATE VIEW ops_read.job_runs AS
SELECT r.job, r.step, r.outcome, r.result_code,
    floor(EXTRACT(EPOCH FROM r.started_at))::bigint AS started_at,
    floor(EXTRACT(EPOCH FROM r.finished_at))::bigint AS finished_at
FROM public.ops_job_runs r
WHERE r.finished_at > now() - interval '7776000 seconds';
END
$views$;
