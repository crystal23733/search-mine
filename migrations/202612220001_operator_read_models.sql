-- What the operator console may read about the game. Its read role reaches these views and no
-- table, so a column that is absent here cannot appear on any operator screen.
CREATE INDEX auth_accounts_nickname_lookup ON auth_accounts (lower(nickname) text_pattern_ops, id);

-- The views have a fixed name and belong to the deployed schema. The game test suite applies
-- this chain to many temporary schemas of one database, which get none.
DO $views$
BEGIN
IF current_schema() <> 'public' THEN
    RETURN;
END IF;

CREATE SCHEMA ops_read;
REVOKE ALL ON SCHEMA ops_read FROM PUBLIC;

-- The same condition the game server starts under; anything else counts as quarantined.
CREATE VIEW ops_read.recovery_state AS
SELECT COALESCE((
    SELECT c.state FROM public.service_recovery_control c
    WHERE c.singleton
      AND c.database_oid = (SELECT d.oid::bigint FROM pg_catalog.pg_database d WHERE d.datname = current_database())
      AND c.schema_oid = 'public'::regnamespace::oid::bigint
), 'quarantined') AS state;

-- A restored database may still hold people who were deleted, so every view below that is
-- built from accounts or their records is empty until recovery has finished.
CREATE VIEW ops_read.account_lookup WITH (security_barrier) AS
SELECT a.id, a.nickname, lower(a.nickname) AS nickname_key,
    to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS created_on,
    to_char(a.last_seen_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS last_seen_on
FROM public.auth_accounts a
WHERE (SELECT r.state FROM ops_read.recovery_state r) = 'active';

-- Results are kept for 90 days. Rows past that wait for cleanup and are already hidden.
CREATE VIEW ops_read.match_summary WITH (security_barrier) AS
SELECT m.id AS match_id, m.room_id IS NOT NULL AS is_room, m.participant_count, m.rules_hash,
    EXISTS (SELECT 1 FROM public.online_match_players b WHERE b.match_id = m.id AND b.is_bot) AS with_bot,
    floor(EXTRACT(EPOCH FROM m.recorded_at))::bigint AS ended_at, m.end_elapsed_ms AS duration_ms, m.reason
FROM public.online_match_results m
WHERE COALESCE(m.retention_started_at, m.recorded_at) > now() - interval '7776000 seconds'
  AND (SELECT r.state FROM ops_read.recovery_state r) = 'active';

-- A deleted account takes its row with it; the summary still tells how many seats there were.
CREATE VIEW ops_read.match_participants WITH (security_barrier) AS
SELECT s.match_id, p.seat, p.account_id, a.nickname, p.is_bot, p.outcome, p.opened_safe,
    p.rank, p.tied, p.forfeited
FROM ops_read.match_summary s
JOIN public.online_match_players p ON p.match_id = s.match_id
LEFT JOIN public.auth_accounts a ON a.id = p.account_id;

CREATE VIEW ops_read.daily_records WITH (security_barrier) AS
SELECT c.id AS completion_id, c.daily_id, c.account_id, a.nickname, c.mistakes,
    c.verified_elapsed_ms, floor(EXTRACT(EPOCH FROM c.completed_at))::bigint AS completed_at
FROM public.daily_completions c
JOIN public.auth_accounts a ON a.id = c.account_id
WHERE c.record_expires_at > now()
  AND (SELECT r.state FROM ops_read.recovery_state r) = 'active';

CREATE VIEW ops_read.daily_status WITH (security_barrier) AS
SELECT d.id AS daily_id, to_char(d.utc_date, 'YYYY-MM-DD') AS day,
    count(c.completion_id) AS completions, count(c.verified_elapsed_ms) AS timed
FROM public.daily_definitions d
LEFT JOIN ops_read.daily_records c ON c.daily_id = d.id
WHERE (SELECT r.state FROM ops_read.recovery_state r) = 'active'
GROUP BY d.id;

-- Counts only, so nobody can be recognised in them. A match is played unless the server failed
-- or cancelled it, as PublicEndReason::completed decides for the game.
CREATE VIEW ops_read.recent_activity AS
SELECT
    (SELECT count(*) FROM public.online_match_results m
        WHERE m.recorded_at > now() - interval '1 day' AND m.reason NOT IN ('server_failure', 'cancelled')) AS completed_matches,
    (SELECT count(*) FROM public.online_match_results m
        WHERE m.recorded_at > now() - interval '1 day' AND m.reason IN ('server_failure', 'cancelled')) AS stopped_matches,
    (SELECT count(*) FROM public.auth_accounts a WHERE a.created_at > now() - interval '1 day') AS new_accounts
WHERE (SELECT r.state FROM ops_read.recovery_state r) = 'active';

-- Already anonymous when stored; raw events stay out of reach.
CREATE VIEW ops_read.metrics AS
SELECT g.metric, to_char(g.period, 'YYYY-MM-DD') AS period, g.computed_at, g.observed_through, g.complete,
    g.participants, g.repeat_accounts, g.human_participations, g.bot_participations,
    g.sample_size, g.retained
FROM public.product_metric_aggregates g
WHERE g.expires_at > EXTRACT(EPOCH FROM now());
END
$views$;
