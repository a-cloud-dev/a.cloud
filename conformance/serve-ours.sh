#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
RUN_ROOT="${CONFORMANCE_RUN_DIR:-/private/tmp/claude-501/s/062253498150/scratchpad/run}"
PORT="${ACLOUD_PORT:-18090}"
PG="-h 127.0.0.1 -p 5499 -U acloud"
BIN="${ACLOUD_BIN:-$RUN_ROOT/bin/acloud-snapshot}"
STATE="$RUN_ROOT/serve-$PORT"

case "${1:?start|stop}" in
start)
  mkdir -p "$STATE/data"
  DB="acloud_serve_${PORT}_$(date +%H%M%S)"
  psql $PG -d postgres -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"$DB\"" >/dev/null
  echo "$DB" > "$STATE/db"
  export DATABASE_URL="postgres://acloud@127.0.0.1:5499/$DB" DATA_DIR="$STATE/data" APP_URL="http://host.docker.internal:$PORT" SERVER_HOST=0.0.0.0 SERVER_PORT="$PORT"
  nohup "$BIN" serve > "$STATE/server.log" 2>&1 &
  echo $! > "$STATE/pid"
  for _ in $(seq 1 120); do
    curl -fs -H "Host: host.docker.internal:$PORT" "http://127.0.0.1:$PORT/status.php" >/dev/null 2>&1 && break
    sleep 1
  done
  : > "$STATE/users.env"
  for name in alice bob; do
    password="$(openssl rand -hex 12)"
    printf '%s\n' "$password" | "$BIN" user:create "$name" --password-stdin >/dev/null
    echo "SUITE_USER_${name^^}=$name:$password" >> "$STATE/users.env"
  done
  echo "url=http://host.docker.internal:$PORT state=$STATE"
  ;;
stop)
  [[ -f "$STATE/pid" ]] && kill "$(cat "$STATE/pid")" 2>/dev/null || true
  sleep 1
  [[ -f "$STATE/db" ]] && psql $PG -d postgres -c "DROP DATABASE IF EXISTS \"$(cat "$STATE/db")\" WITH (FORCE)" >/dev/null || true
  rm -rf "$STATE"
  ;;
esac
