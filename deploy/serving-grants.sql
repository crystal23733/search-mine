-- Apply as the migration owner after the reviewed migrations. No DDL privilege for serving.
BEGIN;
REVOKE ALL ON SCHEMA public FROM liar_app;
GRANT USAGE ON SCHEMA public TO liar_app;
REVOKE ALL ON ALL TABLES IN SCHEMA public FROM liar_app;
REVOKE ALL ON ALL SEQUENCES IN SCHEMA public FROM liar_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON
    auth_accounts, auth_identities, auth_credentials, auth_sessions, auth_transactions,
    auth_deletion_tombstones, auth_apple_revoke_queue, auth_apple_notification_receipts,
    online_match_results, online_match_players, online_active_matches, online_active_players,
    daily_definitions, daily_completions, session_consents
TO liar_app;
GRANT SELECT ON service_recovery_control TO liar_app;
GRANT SELECT, INSERT, DELETE ON auth_identity_tombstones TO liar_app;
GRANT SELECT, INSERT, DELETE ON product_events, optional_product_events TO liar_app;
GRANT UPDATE(id) ON product_events, optional_product_events TO liar_app;
GRANT SELECT, INSERT ON metric_collection TO liar_app;
GRANT UPDATE(coverage_since) ON metric_collection TO liar_app;
GRANT SELECT, INSERT, DELETE ON product_metric_aggregates TO liar_app;
GRANT UPDATE(computed_at, observed_through, complete, participants, repeat_accounts,
    human_participations, bot_participations, sample_size, retained)
ON product_metric_aggregates TO liar_app;
-- Job results: new rows and expired ones only, so a written result cannot be changed.
GRANT SELECT(id, finished_at), INSERT, DELETE ON ops_job_runs TO liar_app;
-- Operator measures: a measure is written once and can only be lifted, never rewritten.
GRANT SELECT, INSERT, DELETE ON account_sanctions TO liar_app;
GRANT UPDATE(lifted_at, lifted_by_operator, lift_reason_code) ON account_sanctions TO liar_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON daily_completion_invalidations TO liar_app;
GRANT SELECT, INSERT, DELETE ON ops_command_receipts TO liar_app;
GRANT SELECT, INSERT, DELETE ON service_notices, maintenance_windows TO liar_app;
GRANT UPDATE(ends_at, withdrawn_at, withdrawn_by_operator, withdraw_reason_code) ON service_notices TO liar_app;
GRANT UPDATE(ends_at, cancelled_at, ended_early_at, closed_by_operator, close_reason_code) ON maintenance_windows TO liar_app;
GRANT SELECT, INSERT, DELETE ON service_notice_texts TO liar_app;
GRANT SELECT ON service_switches TO liar_app;
GRANT UPDATE(enabled, revision, reason_code, updated_by_operator, updated_at) ON service_switches TO liar_app;
-- Player reports: written once; only the handling can change.
GRANT SELECT, INSERT, DELETE ON player_reports TO liar_app;
GRANT UPDATE(status, resolved_at, resolved_by_operator, sanction_id, resolution_reason) ON player_reports TO liar_app;
COMMIT;
