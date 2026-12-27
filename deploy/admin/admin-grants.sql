-- Apply as the migration owner, again after every migration that adds a view. The operator
-- service signs in as liar_admin_auth for its own data and as liar_admin_read for the game's.
BEGIN;
REVOKE ALL ON SCHEMA ops_admin FROM PUBLIC;
REVOKE ALL ON SCHEMA public FROM liar_admin_auth;
REVOKE ALL ON ALL TABLES IN SCHEMA public FROM liar_admin_auth;
REVOKE ALL ON ALL TABLES IN SCHEMA ops_admin FROM liar_admin_auth;
GRANT USAGE ON SCHEMA ops_admin TO liar_admin_auth;
GRANT SELECT, INSERT ON ops_admin.operators TO liar_admin_auth;
GRANT UPDATE (display_name, role, status, disabled_at, revision) ON ops_admin.operators TO liar_admin_auth;
GRANT SELECT, INSERT, UPDATE, DELETE ON
    ops_admin.operator_passkeys, ops_admin.operator_sessions,
    ops_admin.operator_auth_transactions
TO liar_admin_auth;
GRANT SELECT, INSERT, UPDATE ON ops_admin.operator_invitations TO liar_admin_auth;
GRANT SELECT, INSERT ON ops_admin.operator_audit_events TO liar_admin_auth;
-- Removes audit rows a year old, and nothing younger (ADR0116).
REVOKE ALL ON FUNCTION ops_admin.purge_expired_audit(integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ops_admin.purge_expired_audit(integer) TO liar_admin_auth;
REVOKE ALL ON SCHEMA public, ops_admin FROM liar_admin_read;
REVOKE ALL ON ALL TABLES IN SCHEMA public, ops_admin, ops_read FROM liar_admin_read;
GRANT USAGE ON SCHEMA ops_read TO liar_admin_read;
GRANT SELECT ON ALL TABLES IN SCHEMA ops_read TO liar_admin_read;
COMMIT;
