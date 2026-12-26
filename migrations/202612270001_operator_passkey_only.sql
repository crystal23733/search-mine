-- Operators sign in with a passkey alone (#322, ADR0114). The Google step, its columns and the
-- operator identities go away, and an invitation may name the disabled operator it brings back.
-- Every statement tolerates being applied again: the game test suite applies the chain to many
-- temporary schemas of one database while this schema name stays fixed. Re-running the earlier
-- operator migrations recreates the old identity table, which this one removes again.

-- Sign-ins in progress last five minutes; none of them can continue under the new rules.
DELETE FROM ops_admin.operator_auth_transactions;

-- Dropping a column also drops the checks and the unique index that use it.
ALTER TABLE ops_admin.operator_auth_transactions
    DROP COLUMN IF EXISTS state_hash,
    DROP COLUMN IF EXISTS subject_digest,
    DROP COLUMN IF EXISTS digest_key_version;

DO $passkey_only$
DECLARE
    old_check text;
BEGIN
    FOR old_check IN
        SELECT conname FROM pg_constraint
        WHERE conrelid = 'ops_admin.operator_auth_transactions'::regclass
          AND contype = 'c'
          AND pg_get_constraintdef(oid) LIKE '%oauth%'
    LOOP
        EXECUTE format('ALTER TABLE ops_admin.operator_auth_transactions DROP CONSTRAINT IF EXISTS %I', old_check);
    END LOOP;
    -- The name is kept so that re-running the rejoin migration finds it and adds nothing.
    ALTER TABLE ops_admin.operator_auth_transactions
        DROP CONSTRAINT IF EXISTS operator_auth_transactions_named_operator;
    ALTER TABLE ops_admin.operator_auth_transactions
        ADD CONSTRAINT operator_auth_transactions_named_operator CHECK (
            CASE stage
                WHEN 'passkey_register' THEN invitation_id IS NOT NULL
                WHEN 'passkey_assert' THEN invitation_id IS NULL AND operator_id IS NULL
                ELSE false
            END
        );
END
$passkey_only$;

DROP TABLE IF EXISTS ops_admin.operator_identities;

ALTER TABLE ops_admin.operator_invitations
    ADD COLUMN IF NOT EXISTS returning_operator_id uuid REFERENCES ops_admin.operators(id);
