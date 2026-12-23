-- What the operator console reads about measures and invalidated daily records (#287), and the
-- indexes its audit settlement uses.
CREATE INDEX account_sanctions_history ON account_sanctions (account_id, starts_at DESC, id);

-- Console command rows share their key with the game server's receipt.
CREATE INDEX IF NOT EXISTS operator_audit_events_command
    ON ops_admin.operator_audit_events (command_key, outcome) WHERE command_key IS NOT NULL;
CREATE INDEX IF NOT EXISTS operator_audit_events_requested
    ON ops_admin.operator_audit_events (occurred_at, id)
    WHERE outcome = 'requested' AND command_key IS NOT NULL;

DO $views$
BEGIN
IF current_schema() <> 'public' THEN
    RETURN;
END IF;

-- Measures in force, and those that stopped applying within the year they are kept. Operators
-- appear as IDs; the console names them from its own list.
CREATE VIEW ops_read.account_sanctions WITH (security_barrier) AS
SELECT s.id, s.account_id, s.kind, s.reason_code,
    floor(EXTRACT(EPOCH FROM s.starts_at))::bigint AS starts_at,
    floor(EXTRACT(EPOCH FROM s.ends_at))::bigint AS ends_at,
    floor(EXTRACT(EPOCH FROM s.lifted_at))::bigint AS lifted_at,
    s.lift_reason_code, s.issued_by_operator, s.lifted_by_operator
FROM public.account_sanctions s
WHERE (LEAST(s.lifted_at, s.ends_at) IS NULL OR LEAST(s.lifted_at, s.ends_at) > now() - interval '1 year')
  AND (SELECT r.state FROM ops_read.recovery_state r) = 'active';

-- The same rows as before, and whether an operator took each out of the public rankings.
CREATE OR REPLACE VIEW ops_read.daily_records WITH (security_barrier) AS
SELECT c.id AS completion_id, c.daily_id, c.account_id, a.nickname, c.mistakes,
    c.verified_elapsed_ms, floor(EXTRACT(EPOCH FROM c.completed_at))::bigint AS completed_at,
    EXISTS (SELECT 1 FROM public.daily_completion_invalidations i
            WHERE i.completion_id = c.id AND i.restored_at IS NULL) AS invalidated
FROM public.daily_completions c
JOIN public.auth_accounts a ON a.id = c.account_id
WHERE c.record_expires_at > now()
  AND (SELECT r.state FROM ops_read.recovery_state r) = 'active';
END
$views$;
