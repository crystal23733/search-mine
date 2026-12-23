-- What the operator console reads about player reports (#308). The reporter is not part of it:
-- deciding a report does not need them, and the queue must not expose who reported whom.
DO $views$
BEGIN
IF current_schema() <> 'public' THEN
    RETURN;
END IF;

-- Reports from the 90 days they are kept, each with how many kept reports name its target.
CREATE VIEW ops_read.player_reports WITH (security_barrier) AS
SELECT r.id, r.reason_code, r.context_kind, r.context_id, r.target_account_id,
    a.nickname AS target_nickname, r.reported_text, r.status,
    floor(EXTRACT(EPOCH FROM r.created_at))::bigint AS created_at,
    floor(EXTRACT(EPOCH FROM r.resolved_at))::bigint AS resolved_at,
    r.resolution_reason, r.sanction_id, r.resolved_by_operator,
    (SELECT count(*) FROM public.player_reports t
     WHERE t.target_account_id = r.target_account_id
       AND t.created_at > now() - interval '7776000 seconds')::integer AS target_reports
FROM public.player_reports r
JOIN public.auth_accounts a ON a.id = r.target_account_id
WHERE r.created_at > now() - interval '7776000 seconds'
  AND (SELECT s.state FROM ops_read.recovery_state s) = 'active';
END
$views$;
