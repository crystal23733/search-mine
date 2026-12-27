-- The operator dashboard counts accounts created in the last day every ten seconds (#339).
-- Without this the count reads the whole account table each time.
CREATE INDEX IF NOT EXISTS auth_accounts_created_at ON auth_accounts (created_at);
