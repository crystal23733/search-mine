-- Operator measures on accounts and daily records, and one receipt per command key.
-- Codes only: an operator's own words stay in the operator service's audit.
CREATE TABLE account_sanctions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    account_id uuid NOT NULL REFERENCES auth_accounts(id) ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('nickname_reset', 'play_suspension', 'ranking_exclusion')),
    reason_code text NOT NULL CHECK (reason_code IN
        ('offensive_nickname', 'offensive_room_name', 'abusive_play', 'cheating_suspected')),
    starts_at timestamptz NOT NULL,
    -- Null is a measure without an end.
    ends_at timestamptz,
    issued_by_operator uuid NOT NULL,
    issued_at timestamptz NOT NULL,
    lifted_at timestamptz,
    lifted_by_operator uuid,
    lift_reason_code text CHECK (lift_reason_code IN
        ('issued_in_error', 'appeal_accepted', 'early_release')),
    command_key uuid NOT NULL UNIQUE,
    CHECK (ends_at IS NULL OR ends_at >= starts_at),
    -- A reset happens at once and cannot be lifted; it stays as history only.
    CHECK (kind <> 'nickname_reset' OR (ends_at IS NOT NULL AND ends_at = starts_at AND lifted_at IS NULL)),
    CHECK ((lifted_at IS NULL) = (lifted_by_operator IS NULL)
        AND (lifted_at IS NULL) = (lift_reason_code IS NULL)),
    CHECK (lifted_at IS NULL OR lifted_at >= starts_at)
);
CREATE INDEX account_sanctions_active ON account_sanctions (account_id, kind) WHERE lifted_at IS NULL;
-- LEAST skips nulls: the moment a measure stopped applying, or null while it has no end.
CREATE INDEX account_sanctions_expiry ON account_sanctions ((LEAST(lifted_at, ends_at)));

CREATE TABLE daily_completion_invalidations (
    completion_id uuid PRIMARY KEY REFERENCES daily_completions(id) ON DELETE CASCADE,
    reason_code text NOT NULL CHECK (reason_code IN
        ('offensive_nickname', 'offensive_room_name', 'abusive_play', 'cheating_suspected')),
    invalidated_at timestamptz NOT NULL,
    invalidated_by_operator uuid NOT NULL,
    restored_at timestamptz,
    restored_by_operator uuid,
    restore_reason_code text CHECK (restore_reason_code IN
        ('issued_in_error', 'appeal_accepted', 'early_release')),
    command_key uuid NOT NULL UNIQUE,
    CHECK ((restored_at IS NULL) = (restored_by_operator IS NULL)
        AND (restored_at IS NULL) = (restore_reason_code IS NULL)),
    CHECK (restored_at IS NULL OR restored_at >= invalidated_at)
);

CREATE TABLE ops_command_receipts (
    command_key uuid PRIMARY KEY,
    command_kind text NOT NULL CHECK (command_kind ~ '^[a-z][a-z_]*$' AND octet_length(command_kind) <= 48),
    request_digest bytea NOT NULL CHECK (octet_length(request_digest) = 32),
    operator_id uuid NOT NULL,
    result_code text NOT NULL CHECK (result_code IN ('applied', 'unchanged', 'not_found')),
    result_ref uuid,
    accepted_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ops_command_receipts_expiry ON ops_command_receipts (accepted_at);
