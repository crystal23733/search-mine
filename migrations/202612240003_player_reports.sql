-- Player reports (#306). Who reported whom in which match or room, for a reason code. The text
-- is the public name shown at the time, kept only for the two reasons about a name.
CREATE TABLE player_reports (
    id uuid PRIMARY KEY,
    reporter_account_id uuid NOT NULL REFERENCES auth_accounts(id) ON DELETE CASCADE,
    target_account_id uuid NOT NULL REFERENCES auth_accounts(id) ON DELETE CASCADE,
    context_kind text NOT NULL CHECK (context_kind IN ('match', 'room')),
    context_id uuid NOT NULL,
    reason_code text NOT NULL CHECK (reason_code IN
        ('offensive_nickname', 'offensive_room_name', 'abusive_play', 'cheating_suspected')),
    reported_text text CHECK (octet_length(reported_text) BETWEEN 1 AND 256),
    status text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'actioned', 'dismissed')),
    created_at timestamptz NOT NULL DEFAULT now(),
    resolved_at timestamptz,
    resolved_by_operator uuid,
    sanction_id uuid REFERENCES account_sanctions(id) ON DELETE SET NULL,
    CHECK (reporter_account_id <> target_account_id),
    CHECK ((reported_text IS NOT NULL) = (reason_code IN ('offensive_nickname', 'offensive_room_name'))),
    CHECK (reason_code <> 'offensive_room_name' OR context_kind = 'room'),
    CHECK ((status = 'open') = (resolved_at IS NULL)
        AND (resolved_at IS NULL) = (resolved_by_operator IS NULL)),
    CHECK (sanction_id IS NULL OR status = 'actioned'),
    UNIQUE (reporter_account_id, target_account_id, context_kind, context_id)
);
-- The daily limit, the queue, a target's history and the 90-day removal.
CREATE INDEX player_reports_daily ON player_reports (reporter_account_id, created_at);
CREATE INDEX player_reports_queue ON player_reports (status, created_at);
CREATE INDEX player_reports_target ON player_reports (target_account_id);
CREATE INDEX player_reports_expiry ON player_reports (created_at);
CREATE INDEX player_reports_sanction ON player_reports (sanction_id) WHERE sanction_id IS NOT NULL;
