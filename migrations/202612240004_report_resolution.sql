-- Why a report was closed (#307): a dismissal's own reason, or the measure's reason code.
ALTER TABLE player_reports ADD COLUMN resolution_reason text;
-- A missing reason must fail here: a bare IN over NULL would let it through.
ALTER TABLE player_reports ADD CONSTRAINT player_reports_resolution_reason CHECK (
    CASE status
        WHEN 'open' THEN resolution_reason IS NULL
        WHEN 'dismissed' THEN
            coalesce(resolution_reason IN ('no_violation', 'insufficient_evidence'), false)
        WHEN 'actioned' THEN coalesce(resolution_reason IN
            ('offensive_nickname', 'offensive_room_name', 'abusive_play', 'cheating_suspected'), false)
        ELSE false
    END
);
