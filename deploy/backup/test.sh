#!/bin/sh
# Tries hushfire-backup against a real Postgres: a round trip, what expires, and what's refused. Run it as a login
# that can make databases and roles, with PGHOST, PGPORT, PGUSER and PGPASSWORD set, and age and Postgres's own
# programs installed. It makes two databases of its own and drops them.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
from="backup_test_from_$$"
to="backup_test_to_$$"
role="backup_test_role_$$"
export BACKUP_DIR="$work/kept" BACKUP_KEY_FILE="$work/key.txt"
finish() {
  psql -XqAt -d postgres -c "DROP DATABASE IF EXISTS $from" -c "DROP DATABASE IF EXISTS $to" -c "DROP ROLE IF EXISTS $role" 2>/dev/null
  rm -rf "$work"
}
trap finish EXIT
mkdir "$BACKUP_DIR"
backup() { sh "$here/hushfire-backup" "$@" >"$work/said" 2>&1; }
on() { psql -XqAt -v ON_ERROR_STOP=1 -d "$@"; }
is() {
  [ "$2" = "$3" ] || {
    echo "FAILED: $1: '$2' instead of '$3'"
    cat "$work/said"
    exit 1
  }
  echo "ok: $1"
}
refuses() {
  what=$1
  shift
  if backup "$@"; then is "$what" done refused; else echo "ok: $what"; fi
}
count() { find "$BACKUP_DIR" -name "$1" | wc -l | tr -d ' '; }

age-keygen -o "$BACKUP_KEY_FILE" 2>/dev/null
age-keygen -o "$work/other.txt" 2>/dev/null
on postgres -c "CREATE DATABASE $from" -c "CREATE DATABASE $to" -c "CREATE ROLE $role"
on "$from" -c "CREATE TABLE sessions (id int)" -c "INSERT INTO sessions VALUES (1)" \
  -c "CREATE TABLE names (tenant text, name text)" -c "INSERT INTO names VALUES ('club', 'a secret name')" \
  -c "ALTER TABLE names ENABLE ROW LEVEL SECURITY" -c "ALTER TABLE names FORCE ROW LEVEL SECURITY" \
  -c "CREATE POLICY tenant ON names USING (false)" -c "GRANT SELECT ON names TO $role"

export PGDATABASE="$from"
on "$from" -c "GRANT SELECT ON ALL TABLES IN SCHEMA public TO $role" -c "ALTER ROLE $role LOGIN PASSWORD '$role'"
refuses "nothing is written without a key to encrypt it to" now
BACKUP_RECIPIENT=$(age-keygen -y "$BACKUP_KEY_FILE")
export BACKUP_RECIPIENT
refuses "it says when there's no recent backup" recent
backup now || is "a backup" failed made
file=$(find "$BACKUP_DIR" -name 'hushfire-*.dump.age')
is "one backup, and nothing left half made" "$(count '*')" 2
is "it can't be read as it is" "$(grep -c 'a secret name' "$file" || true)" 0
backup recent || is "a recent backup" missing there

PGUSER="$role" PGPASSWORD="$role" refuses "a login that can't see every row makes no backup" now
is "or part of one" "$(count '*')" 2
export PGDATABASE="$to"
BACKUP_KEY_FILE="$work/other.txt" refuses "another key doesn't open it" restore "$file"
head -c "$(($(wc -c <"$file") - 40))" "$file" >"$work/short"
refuses "one that's cut short isn't restored" restore "$work/short"
is "and nothing of it was" "$(on "$to" -c "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'")" 0
backup restore "$file" || is "restoring" failed done
is "what was in it is back, whatever its policy hides" "$(on "$to" -c 'SELECT name FROM names')" "a secret name"
is "with row-level security" "$(on "$to" -c "SELECT relforcerowsecurity FROM pg_class WHERE relname = 'names'")" t
is "and what the server may do" "$(on "$to" -c "SELECT has_table_privilege('$role', 'names', 'SELECT')")" t
is "nobody is signed in" "$(on "$to" -c 'SELECT count(*) FROM sessions')" 0
refuses "a database with something in it is left alone" restore "$file"

export PGDATABASE="$from"
touch -t 202001010000 "$BACKUP_DIR/hushfire-2020-01-01T00-00-00Z.dump.age" "$BACKUP_DIR/something-else"
touch "$BACKUP_DIR/hold"
# They're named by the second.
sleep 1
backup now
is "nothing expires while it's on hold" "$(count 'hushfire-2020*')" 1
rm "$BACKUP_DIR/hold"
sleep 1
backup now
is "old ones expire" "$(count 'hushfire-2020*')" 0
is "newer ones and other files stay" "$(count 'hushfire-*') $(count 'something-else')" "3 1"
PGDATABASE=nowhere refuses "a backup that fails says so" now
is "and leaves nothing behind" "$(count '*.partial')" 0

sh "$here/hushfire-backup" every-day >"$work/said" 2>&1 &
daily=$!
until grep -q "wrote" "$work/said"; do sleep 1; done
kill "$daily"
(sleep 5 && kill -9 "$daily") 2>/dev/null &
stopped=0
wait "$daily" || stopped=$?
is "the daily one stops when it's told to" "$stopped" 0
echo "every check passed"
