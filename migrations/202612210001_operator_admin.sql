-- Operator-only data. The serving role never receives access to this schema.
-- The schema name is fixed while the game test suite applies this chain to many temporary
-- schemas of one database, so every statement has to tolerate being applied again.
CREATE SCHEMA IF NOT EXISTS ops_admin;
REVOKE ALL ON SCHEMA ops_admin FROM PUBLIC;

CREATE TABLE IF NOT EXISTS ops_admin.operators (
    id uuid PRIMARY KEY,
    display_name text NOT NULL CHECK (octet_length(display_name) BETWEEN 2 AND 512),
    role text NOT NULL CHECK (role IN ('viewer', 'moderator', 'owner')),
    status text NOT NULL CHECK (status IN ('active', 'disabled')),
    created_by uuid REFERENCES ops_admin.operators(id),
    created_at bigint NOT NULL CHECK (created_at BETWEEN 0 AND 253402300799),
    disabled_at bigint CHECK (disabled_at BETWEEN created_at AND 253402300799),
    revision bigint NOT NULL DEFAULT 1 CHECK (revision > 0),
    CHECK ((status = 'disabled') = (disabled_at IS NOT NULL))
);

CREATE TABLE IF NOT EXISTS ops_admin.operator_identities (
    id uuid PRIMARY KEY,
    operator_id uuid NOT NULL UNIQUE REFERENCES ops_admin.operators(id),
    provider text NOT NULL CHECK (provider = 'google'),
    subject_digest bytea NOT NULL CHECK (octet_length(subject_digest) = 32),
    digest_key_version integer NOT NULL CHECK (digest_key_version > 0),
    linked_at bigint NOT NULL,
    UNIQUE (provider, digest_key_version, subject_digest)
);

CREATE TABLE IF NOT EXISTS ops_admin.operator_passkeys (
    id uuid PRIMARY KEY,
    operator_id uuid NOT NULL REFERENCES ops_admin.operators(id),
    credential_id bytea NOT NULL UNIQUE CHECK (octet_length(credential_id) BETWEEN 1 AND 1023),
    credential jsonb NOT NULL,
    label text NOT NULL CHECK (octet_length(label) BETWEEN 1 AND 512),
    created_at bigint NOT NULL,
    last_used_at bigint
);
CREATE INDEX IF NOT EXISTS operator_passkeys_owner ON ops_admin.operator_passkeys (operator_id);

CREATE TABLE IF NOT EXISTS ops_admin.operator_invitations (
    id uuid PRIMARY KEY,
    code_hash bytea NOT NULL UNIQUE CHECK (octet_length(code_hash) = 32),
    role text NOT NULL CHECK (role IN ('viewer', 'moderator', 'owner')),
    created_by uuid REFERENCES ops_admin.operators(id),
    created_at bigint NOT NULL,
    expires_at bigint NOT NULL CHECK (expires_at >= created_at),
    consumed_at bigint,
    consumed_operator_id uuid REFERENCES ops_admin.operators(id),
    CHECK (created_by IS NOT NULL OR role = 'owner'),
    CHECK ((consumed_at IS NULL) = (consumed_operator_id IS NULL))
);

CREATE TABLE IF NOT EXISTS ops_admin.operator_sessions (
    id uuid PRIMARY KEY,
    operator_id uuid NOT NULL REFERENCES ops_admin.operators(id),
    token_hash bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    created_at bigint NOT NULL,
    last_seen_at bigint NOT NULL,
    idle_expires_at bigint NOT NULL,
    absolute_expires_at bigint NOT NULL CHECK (absolute_expires_at > created_at),
    last_reauth_at bigint,
    revoked_at bigint,
    ceremony_kind text CHECK (ceremony_kind IN ('reauth', 'passkey_add')),
    ceremony_state jsonb,
    ceremony_expires_at bigint,
    CHECK (idle_expires_at <= absolute_expires_at),
    CHECK ((ceremony_kind IS NULL) = (ceremony_state IS NULL)
        AND (ceremony_kind IS NULL) = (ceremony_expires_at IS NULL))
);
CREATE INDEX IF NOT EXISTS operator_sessions_owner ON ops_admin.operator_sessions (operator_id);

CREATE TABLE IF NOT EXISTS ops_admin.operator_auth_transactions (
    id uuid PRIMARY KEY,
    browser_hash bytea NOT NULL UNIQUE CHECK (octet_length(browser_hash) = 32),
    state_hash bytea UNIQUE CHECK (octet_length(state_hash) = 32),
    stage text NOT NULL CHECK (stage IN ('oauth', 'verifying', 'passkey_register', 'passkey_assert')),
    invitation_id uuid REFERENCES ops_admin.operator_invitations(id) ON DELETE CASCADE,
    operator_id uuid REFERENCES ops_admin.operators(id),
    subject_digest bytea CHECK (octet_length(subject_digest) = 32),
    digest_key_version integer CHECK (digest_key_version > 0),
    webauthn_state jsonb,
    expires_at bigint NOT NULL,
    CHECK ((stage = 'oauth') = (state_hash IS NOT NULL)),
    CHECK ((stage IN ('passkey_register', 'passkey_assert')) = (subject_digest IS NOT NULL)),
    CHECK ((subject_digest IS NULL) = (digest_key_version IS NULL)),
    CHECK ((stage = 'passkey_assert') = (operator_id IS NOT NULL)),
    CHECK (stage <> 'passkey_register' OR invitation_id IS NOT NULL)
);

-- Append-only for the operator service: its role only receives INSERT and SELECT.
CREATE TABLE IF NOT EXISTS ops_admin.operator_audit_events (
    id uuid PRIMARY KEY,
    occurred_at bigint NOT NULL,
    operator_id uuid REFERENCES ops_admin.operators(id),
    request_id uuid NOT NULL,
    action text NOT NULL CHECK (action ~ '^[a-z][a-z_]*(\.[a-z][a-z_]*)+$' AND octet_length(action) <= 64),
    target_kind text CHECK (target_kind ~ '^[a-z][a-z_]*$' AND octet_length(target_kind) <= 32),
    target_ref text CHECK (octet_length(target_ref) <= 64),
    outcome text NOT NULL CHECK (outcome IN ('requested', 'succeeded', 'failed', 'denied')),
    reason_code text CHECK (reason_code ~ '^[a-z][a-z_]*$' AND octet_length(reason_code) <= 64),
    command_key uuid,
    detail jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(detail) = 'object'),
    CHECK ((target_kind IS NULL) = (target_ref IS NULL))
);
CREATE INDEX IF NOT EXISTS operator_audit_events_operator
    ON ops_admin.operator_audit_events (operator_id, id DESC);
