-- Operator audit rows are kept for a year (ADR0116, #340). The operator service may only add
-- and read them, so removing the expired ones goes through this function, which runs as its
-- owner and reads the time itself: a caller cannot reach younger rows by passing a later time.
-- The year is the proposal awaiting legal review (#342).
-- Every statement tolerates being applied again: the game test suite applies the chain to many
-- temporary schemas of one database while this schema name stays fixed.
CREATE INDEX IF NOT EXISTS operator_audit_events_occurred
    ON ops_admin.operator_audit_events (occurred_at);

CREATE OR REPLACE FUNCTION ops_admin.purge_expired_audit(batch integer)
RETURNS integer
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $purge$
DECLARE
    removed integer;
BEGIN
    IF batch IS NULL OR batch < 1 OR batch > 1000 THEN
        RAISE EXCEPTION 'batch must be between 1 and 1000' USING ERRCODE = 'invalid_parameter_value';
    END IF;
    DELETE FROM ops_admin.operator_audit_events
    WHERE id IN (
        SELECT id FROM ops_admin.operator_audit_events
        WHERE occurred_at < extract(epoch FROM now() - interval '1 year')
        ORDER BY occurred_at, id
        LIMIT batch
    );
    GET DIAGNOSTICS removed = ROW_COUNT;
    RETURN removed;
END
$purge$;

-- Functions are executable by everyone unless taken back; admin-grants.sql gives it to the
-- operator service alone.
REVOKE ALL ON FUNCTION ops_admin.purge_expired_audit(integer) FROM PUBLIC;
