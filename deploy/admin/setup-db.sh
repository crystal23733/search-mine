#!/bin/sh
set -eu
# Host-run step: creates or updates the operator service's two database roles. Safe to repeat,
# and required again after a password change, a restored backup or a game update that adds views.
fail() {
    printf '%s\n' "$1" >&2
    exit 1
}
secret() {
    value=$(cat "/run/secrets/$1" 2>/dev/null) || fail "Missing secret: $1"
    [ -n "$value" ] || fail "Missing secret: $1"
    printf '%s' "$value"
}
LIAR_ADMIN_DB_PASSWORD=$(secret admin_db_password)
LIAR_ADMIN_READ_DB_PASSWORD=$(secret admin_read_db_password)
[ "$LIAR_ADMIN_DB_PASSWORD" != "$LIAR_ADMIN_READ_DB_PASSWORD" ] || fail 'The two operator roles need different passwords'
export LIAR_ADMIN_DB_PASSWORD LIAR_ADMIN_READ_DB_PASSWORD
export PGHOST=postgres PGPORT=5432 PGDATABASE=liar
PGPASSWORD=$(secret db_admin_password)
export PGPASSWORD
if ! psql --no-psqlrc --set=ON_ERROR_STOP=1 --username postgres >/dev/null 2>&1 <<'SQL'
\getenv password LIAR_ADMIN_DB_PASSWORD
\getenv read_password LIAR_ADMIN_READ_DB_PASSWORD
-- A failing statement must not copy the password into the server's log.
SET log_statement = 'none';
SET log_min_error_statement = 'panic';
SELECT 'CREATE ROLE liar_admin_auth'
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'liar_admin_auth') \gexec
ALTER ROLE liar_admin_auth LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS
    CONNECTION LIMIT 8 PASSWORD :'password';
GRANT CONNECT ON DATABASE liar TO liar_admin_auth;
SELECT 'CREATE ROLE liar_admin_read'
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'liar_admin_read') \gexec
-- Reads only, briefly, through a few connections, so looking never competes with playing.
ALTER ROLE liar_admin_read LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS
    CONNECTION LIMIT 6 PASSWORD :'read_password';
ALTER ROLE liar_admin_read SET default_transaction_read_only = on;
ALTER ROLE liar_admin_read SET statement_timeout = '3s';
GRANT CONNECT ON DATABASE liar TO liar_admin_read;
SQL
then
    fail 'Operator database role setup failed'
fi
unset LIAR_ADMIN_DB_PASSWORD LIAR_ADMIN_READ_DB_PASSWORD
PGPASSWORD=$(secret db_owner_password)
psql --no-psqlrc --set=ON_ERROR_STOP=1 --username liar_owner --file=/scripts/admin-grants.sql >/dev/null 2>&1 ||
    fail 'Operator database grants failed; apply the game migrations first'
printf '%s\n' 'Operator database roles are ready'
