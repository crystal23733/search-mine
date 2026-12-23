-- Notices, maintenance windows and feature switches (#298). Their state is read from their
-- times, so nothing has to move a row from one state to the next.
CREATE TABLE service_notices (
    id uuid PRIMARY KEY,
    kind text NOT NULL CHECK (kind IN ('info', 'incident', 'maintenance')),
    starts_at timestamptz NOT NULL,
    ends_at timestamptz NOT NULL,
    reason_code text NOT NULL CHECK (reason_code IN
        ('planned_maintenance', 'incident_response', 'service_announcement', 'abuse_mitigation', 'issued_in_error')),
    created_by_operator uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    withdrawn_at timestamptz,
    withdrawn_by_operator uuid,
    withdraw_reason_code text CHECK (withdraw_reason_code IN
        ('planned_maintenance', 'incident_response', 'service_announcement', 'abuse_mitigation', 'issued_in_error')),
    command_key uuid NOT NULL UNIQUE,
    CHECK (ends_at > starts_at),
    CHECK ((withdrawn_at IS NULL) = (withdrawn_by_operator IS NULL)
        AND (withdrawn_at IS NULL) = (withdraw_reason_code IS NULL))
);
-- LEAST skips nulls: when a notice stopped showing.
CREATE INDEX service_notices_expiry ON service_notices ((LEAST(withdrawn_at, ends_at)));

CREATE TABLE service_notice_texts (
    notice_id uuid NOT NULL REFERENCES service_notices(id) ON DELETE CASCADE,
    locale text NOT NULL CHECK (locale IN ('en', 'ko', 'ja', 'zh-CN', 'es', 'pt-BR', 'de', 'fr')),
    title text NOT NULL CHECK (octet_length(title) BETWEEN 1 AND 160),
    body text NOT NULL CHECK (octet_length(body) BETWEEN 1 AND 1120),
    PRIMARY KEY (notice_id, locale)
);

CREATE TABLE maintenance_windows (
    id uuid PRIMARY KEY,
    notice_id uuid NOT NULL UNIQUE REFERENCES service_notices(id) ON DELETE CASCADE,
    starts_at timestamptz NOT NULL,
    ends_at timestamptz NOT NULL,
    reason_code text NOT NULL CHECK (reason_code IN
        ('planned_maintenance', 'incident_response', 'service_announcement', 'abuse_mitigation', 'issued_in_error')),
    created_by_operator uuid NOT NULL,
    cancelled_at timestamptz,
    ended_early_at timestamptz,
    closed_by_operator uuid,
    close_reason_code text CHECK (close_reason_code IN
        ('planned_maintenance', 'incident_response', 'service_announcement', 'abuse_mitigation', 'issued_in_error')),
    command_key uuid NOT NULL UNIQUE,
    CHECK (ends_at > starts_at),
    CHECK (cancelled_at IS NULL OR ended_early_at IS NULL),
    CHECK ((cancelled_at IS NULL AND ended_early_at IS NULL) = (closed_by_operator IS NULL)
        AND (closed_by_operator IS NULL) = (close_reason_code IS NULL))
);
CREATE INDEX maintenance_windows_open ON maintenance_windows (starts_at, ends_at) WHERE cancelled_at IS NULL;

CREATE TABLE service_switches (
    key text PRIMARY KEY CHECK (key IN
        ('quick_match', 'friend_rooms', 'multiplayer_rooms', 'bot_backfill', 'daily_official', 'player_reports', 'ads')),
    enabled boolean NOT NULL,
    revision bigint NOT NULL CHECK (revision >= 0),
    reason_code text CHECK (reason_code IN
        ('planned_maintenance', 'incident_response', 'service_announcement', 'abuse_mitigation', 'issued_in_error')),
    updated_by_operator uuid,
    updated_at timestamptz,
    CHECK ((updated_at IS NULL) = (updated_by_operator IS NULL)
        AND (updated_at IS NULL) = (reason_code IS NULL))
);
INSERT INTO service_switches (key, enabled, revision)
SELECT key, true, 0 FROM unnest(ARRAY['quick_match', 'friend_rooms', 'multiplayer_rooms', 'bot_backfill',
    'daily_official', 'player_reports', 'ads']) AS key;

ALTER TABLE ops_command_receipts DROP CONSTRAINT ops_command_receipts_result_code_check;
ALTER TABLE ops_command_receipts ADD CONSTRAINT ops_command_receipts_result_code_check
    CHECK (result_code IN ('applied', 'unchanged', 'not_found', 'conflict'));
