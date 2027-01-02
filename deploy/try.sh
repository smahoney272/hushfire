#!/usr/bin/env bash
# Starts the Compose file's small instance as an operator would, with HTTPS, and checks that it works. It's for CI
# and for trying a change to anything in this folder. Run it from the repository root with Docker running.
#
# It has a project name of its own, so it leaves another instance on the machine alone, and deletes what it made.
set -euo pipefail

password() { head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n'; }

http_port="${HUSHFIRE_HTTP_PORT:-18080}"
https_port="${HUSHFIRE_HTTPS_PORT:-18443}"

settings="$(mktemp)"
cat > "$settings" <<END
COMPOSE_PROFILES=https
HUSHFIRE_DOMAIN=localhost
HUSHFIRE_HTTP_PORT=$http_port
HUSHFIRE_HTTPS_PORT=$https_port
POSTGRES_PASSWORD=$(password)
HUSHFIRE_SERVER_PASSWORD=$(password)
VALKEY_PASSWORD=$(password)
END
compose() { docker compose --project-name hushfire-try --env-file "$settings" -f deploy/compose.yaml "$@"; }

finish() {
  local result=$?
  if [ "$result" -ne 0 ]; then compose logs --no-color --tail 60 || true; fi
  compose down --volumes --remove-orphans || true
  rm -f "$settings"
  exit "$result"
}
trap finish EXIT

fail() { echo "FAILED: $1" >&2; exit 1; }

# Caddy signs localhost's certificate itself, so nothing outside is asked for one.
ask() {
  curl --silent --show-error --insecure --max-time 10 \
    --connect-to "localhost:443:127.0.0.1:$https_port" \
    --connect-to "localhost:80:127.0.0.1:$http_port" \
    "$@"
}

compose up --build --detach

for _ in $(seq 60); do
  if ready="$(ask https://localhost/health/ready 2> /dev/null)" && [ "$ready" = '{"status":"ok"}' ]; then break; fi
  sleep 2
done
[ "${ready:-}" = '{"status":"ok"}' ] || fail "the server isn't ready through the proxy: ${ready:-no answer}"

page="$(ask --header 'Accept: text/html' https://localhost/online)"
grep -q '<title>Hushfire</title>' <<< "$page" || fail "the page doesn't have the instance's name"
if grep -q '%INSTANCE_' <<< "$page"; then fail "the page has a place nothing filled"; fi

script="$(grep -o '/assets/index-[^"]*\.js' <<< "$page" | head -1)"
[ -n "$script" ] || fail "the page doesn't start the app"
kept="$(ask --head "https://localhost$script")"
grep -qi '^cache-control:.*immutable' <<< "$kept" || fail "the app's script isn't kept by browsers"

ask https://localhost/api/instance | grep -q '"name":"Hushfire"' || fail "the server doesn't answer the app"
ask --head http://localhost/ | grep -qi '^location: https://localhost/' || fail "http doesn't lead to https"

echo "The Compose file's instance works."
