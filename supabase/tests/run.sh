#!/usr/bin/env bash
# Tests the migrations on a throwaway database of a local PostgreSQL. Needs a role
# that may create databases and roles (PGHOST, PGUSER and so on as usual).
set -euo pipefail
cd "$(dirname "$0")/.."
database="freergb_test_$$"
createdb "$database"
trap 'dropdb "$database"; psql -qd postgres -c "drop role if exists anon, authenticated"' EXIT
run() { psql -qX -v ON_ERROR_STOP=1 -o /dev/null -d "$database" "$@"; }
run -f tests/platform.sql
for file in migrations/*.sql; do
  # pg_cron needs a server setting; platform.sql stands in for it.
  grep -v 'create extension if not exists pg_cron' "$file" | run
done
run -f tests/online_services.sql
