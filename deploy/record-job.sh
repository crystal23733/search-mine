#!/bin/sh
set -eu
# Writes how one scheduled host step ended. The values arrive as psql variables, so they are
# never part of the statement text, and the table's checks refuse anything but short codes.
PGPASSWORD=$(cat /run/secrets/db_serving_password) || exit 1
[ -n "$PGPASSWORD" ] || exit 1
export PGPASSWORD
export PGHOST=postgres PGPORT=5432 PGUSER=liar_app PGDATABASE=liar PGCONNECT_TIMEOUT=5
if ! psql --no-psqlrc --set=ON_ERROR_STOP=1 >/dev/null 2>&1 <<'SQL'
\getenv job LIAR_JOB
\getenv step LIAR_JOB_STEP
\getenv outcome LIAR_JOB_OUTCOME
\getenv code LIAR_JOB_CODE
\getenv started LIAR_JOB_STARTED
\getenv finished LIAR_JOB_FINISHED
SET statement_timeout = '5s';
WITH expired AS (
    DELETE FROM ops_job_runs WHERE id IN (
        SELECT id FROM ops_job_runs WHERE finished_at < now() - interval '7776000 seconds'
        ORDER BY finished_at LIMIT 100))
INSERT INTO ops_job_runs(job, step, outcome, result_code, started_at, finished_at)
VALUES (:'job', :'step', :'outcome', :'code', to_timestamp(:'started'::bigint), to_timestamp(:'finished'::bigint));
SQL
then
    printf '%s\n' 'Job result was not recorded' >&2
    exit 1
fi
