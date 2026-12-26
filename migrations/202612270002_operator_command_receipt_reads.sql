-- What the operator console reads of the game's command receipts (#330): enough to match each
-- applied command with its audit. Who sent it, the request digest and what it named are left out.
DO $views$
BEGIN
IF current_schema() <> 'public' THEN
    RETURN;
END IF;

-- About commands, not players, so a recovery check does not hide them.
CREATE OR REPLACE VIEW ops_read.command_receipts WITH (security_barrier) AS
SELECT r.command_key, r.command_kind, r.result_code,
    floor(EXTRACT(EPOCH FROM r.accepted_at))::bigint AS accepted_at
FROM public.ops_command_receipts r;
END
$views$;
