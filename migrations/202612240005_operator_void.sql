-- An operator's void (#311): a match ended like a server failure, kept under its own name.
ALTER TABLE online_match_results DROP CONSTRAINT online_match_results_reason_check;
ALTER TABLE online_match_results ADD CONSTRAINT online_match_results_reason_check CHECK (
    reason IN ('clear','timeout','forfeit','abandoned','server_failure','cancelled','operator_void')
);

-- The same fact shape as before, with the new end allowed. The old check was unnamed, so it is
-- found by what it says; none or two found fails the migration.
DO $drop$
DECLARE
    found text[];
BEGIN
    SELECT array_agg(conname) INTO found FROM pg_constraint
    WHERE conrelid = 'product_events'::regclass AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%end_reason%';
    IF cardinality(found) IS DISTINCT FROM 1 THEN
        RAISE EXCEPTION 'expected one product_events end_reason check, found %', found;
    END IF;
    EXECUTE format('ALTER TABLE product_events DROP CONSTRAINT %I', found[1]);
END
$drop$;
ALTER TABLE product_events ADD CONSTRAINT product_events_source CHECK (
    (online_match_id IS NOT NULL AND daily_completion_id IS NULL
     AND opponent_type IS NOT NULL AND opponent_type IN ('human','bot')
     AND end_reason IS NOT NULL
     AND end_reason IN ('clear','timeout','forfeit','abandoned','server_failure','cancelled','operator_void')
     AND utc_date IS NULL AND mistakes IS NULL AND trust IS NULL)
    OR
    (daily_completion_id IS NOT NULL AND online_match_id IS NULL
     AND opponent_type IS NULL AND end_reason IS NULL
     AND utc_date IS NOT NULL AND utc_date BETWEEN DATE '1970-01-01' AND DATE '9999-12-31'
     AND mistakes IS NOT NULL AND mistakes BETWEEN 0 AND 65535
     AND trust IS NOT NULL AND trust IN ('verified_completion','verified_time'))
);

DO $views$
BEGIN
IF current_schema() <> 'public' THEN
    RETURN;
END IF;

-- A voided match was stopped, as PublicEndReason::completed decides for the game.
CREATE OR REPLACE VIEW ops_read.recent_activity AS
SELECT
    (SELECT count(*) FROM public.online_match_results m
        WHERE m.recorded_at > now() - interval '1 day'
          AND m.reason NOT IN ('server_failure', 'cancelled', 'operator_void')) AS completed_matches,
    (SELECT count(*) FROM public.online_match_results m
        WHERE m.recorded_at > now() - interval '1 day'
          AND m.reason IN ('server_failure', 'cancelled', 'operator_void')) AS stopped_matches,
    (SELECT count(*) FROM public.auth_accounts a WHERE a.created_at > now() - interval '1 day') AS new_accounts
WHERE (SELECT r.state FROM ops_read.recovery_state r) = 'active';
END
$views$;
