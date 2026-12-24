-- A disabled operator comes back through a new invitation (#319). The passkey registration of
-- that enrollment remembers whom it brings back, so the register stage may name an operator.
-- Only a passkey assertion must name one; the OAuth steps still name nobody.
-- Every statement tolerates being applied again: the game test suite applies the chain to many
-- temporary schemas of one database while this schema name stays fixed.
DO $rejoin$
DECLARE
    old_check text;
BEGIN
    SELECT conname INTO old_check
    FROM pg_constraint
    WHERE conrelid = 'ops_admin.operator_auth_transactions'::regclass
      AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%(stage = ''passkey_assert''::text) = (operator_id IS NOT NULL)%';
    IF old_check IS NOT NULL THEN
        EXECUTE format('ALTER TABLE ops_admin.operator_auth_transactions DROP CONSTRAINT %I', old_check);
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conrelid = 'ops_admin.operator_auth_transactions'::regclass
          AND conname = 'operator_auth_transactions_named_operator'
    ) THEN
        ALTER TABLE ops_admin.operator_auth_transactions
            ADD CONSTRAINT operator_auth_transactions_named_operator CHECK (
                CASE stage
                    WHEN 'passkey_assert' THEN operator_id IS NOT NULL
                    WHEN 'passkey_register' THEN true
                    ELSE operator_id IS NULL
                END
            );
    END IF;
END
$rejoin$;
