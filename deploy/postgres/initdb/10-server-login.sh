#!/bin/sh
# Makes the server's own database login when Postgres first starts with an empty volume. The
# development runner (scripts/dev.mjs) runs the same file on every start, for older volumes.
set -eu
psql --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" \
  -v login="${HUSHFIRE_SERVER_LOGIN:-hushfire_app}" \
  -v password="${HUSHFIRE_SERVER_PASSWORD:-hushfire-server-local}" \
  -f /etc/hushfire/server-login.sql
