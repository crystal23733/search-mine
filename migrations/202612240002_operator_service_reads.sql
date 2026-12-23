-- What the operator console reads about notices, maintenance windows and switches (#300).
-- These are about the service, not about anyone, so a recovery does not hide them.
DO $views$
BEGIN
IF current_schema() <> 'public' THEN
    RETURN;
END IF;

-- Still to come or showing, or stopped within 30 days. The state is read from the times by the
-- database clock, the same one the game server's commands use.
CREATE VIEW ops_read.service_notices WITH (security_barrier) AS
SELECT n.id, n.kind, n.reason_code,
    CASE WHEN n.withdrawn_at IS NOT NULL THEN 'withdrawn'
         WHEN now() < n.starts_at THEN 'scheduled'
         WHEN now() < n.ends_at THEN 'showing'
         ELSE 'ended' END AS state,
    floor(EXTRACT(EPOCH FROM n.starts_at))::bigint AS starts_at,
    floor(EXTRACT(EPOCH FROM n.ends_at))::bigint AS ends_at,
    floor(EXTRACT(EPOCH FROM n.withdrawn_at))::bigint AS withdrawn_at,
    n.created_by_operator, n.withdrawn_by_operator,
    COALESCE((SELECT jsonb_agg(jsonb_build_object('locale', t.locale, 'title', t.title, 'body', t.body)
                               ORDER BY array_position(ARRAY['en','ko','ja','zh-CN','es','pt-BR','de','fr'], t.locale))
              FROM public.service_notice_texts t WHERE t.notice_id = n.id), '[]'::jsonb) AS texts
FROM public.service_notices n
WHERE LEAST(n.withdrawn_at, n.ends_at) > now() - interval '30 days';

CREATE VIEW ops_read.maintenance_windows WITH (security_barrier) AS
SELECT w.id, w.reason_code, w.close_reason_code,
    CASE WHEN w.cancelled_at IS NOT NULL THEN 'cancelled'
         WHEN now() < w.starts_at THEN 'scheduled'
         WHEN now() < w.ends_at THEN 'active'
         ELSE 'ended' END AS state,
    floor(EXTRACT(EPOCH FROM w.starts_at))::bigint AS starts_at,
    floor(EXTRACT(EPOCH FROM w.ends_at))::bigint AS ends_at,
    w.ended_early_at IS NOT NULL AS ended_early,
    w.created_by_operator, w.closed_by_operator
FROM public.maintenance_windows w
WHERE COALESCE(w.cancelled_at, w.ends_at) > now() - interval '30 days';

CREATE VIEW ops_read.service_switches WITH (security_barrier) AS
SELECT s.key, s.enabled, s.revision, s.reason_code,
    floor(EXTRACT(EPOCH FROM s.updated_at))::bigint AS updated_at,
    s.updated_by_operator
FROM public.service_switches s;
END
$views$;
