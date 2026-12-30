#!/usr/bin/env bash
set -euo pipefail

RUN_ROOT="${CONFORMANCE_RUN_DIR:-/private/tmp/claude-501/s/062253498150/scratchpad/run}"
HERE="$(cd "$(dirname "$0")" && pwd)"
FRONT="${ACLOUD_PORT:-18100}"
STATE="$RUN_ROOT/cluster-$FRONT"
BIN="${ACLOUD_BIN:-$RUN_ROOT/bin/acloud-snapshot}"
PG="-h 127.0.0.1 -p 5499 -U acloud"
REPLICAS="${REPLICAS:-2}"

case "${1:?start|stop|kill N|revive N|rss}" in
start)
  mkdir -p "$STATE/data"
  DB="acloud_cluster_${FRONT}_$(date +%H%M%S)"
  psql $PG -d postgres -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"$DB\"" >/dev/null
  echo "$DB" > "$STATE/db"
  export DATABASE_URL="postgres://acloud@127.0.0.1:5499/$DB" DATA_DIR="$STATE/data" APP_URL="http://host.docker.internal:$FRONT" SERVER_HOST=127.0.0.1
  printf 'export DATABASE_URL=%q DATA_DIR=%q APP_URL=%q SERVER_HOST=127.0.0.1\n' "$DATABASE_URL" "$DATA_DIR" "$APP_URL" > "$STATE/env"
  ports=()
  for i in $(seq 1 "$REPLICAS"); do
    port=$((FRONT + i))
    ports+=("$port")
    SERVER_PORT="$port" nohup "$BIN" serve > "$STATE/replica$i.log" 2>&1 &
    echo $! >> "$STATE/pids"
    echo $! > "$STATE/pid$i"
    for _ in $(seq 1 120); do
      curl -fs -H "Host: host.docker.internal:$FRONT" "http://127.0.0.1:$port/status.php" >/dev/null 2>&1 && break
      sleep 1
    done
  done
  nohup python3 "$HERE/tools/lb.py" "$FRONT" "$STATE/lb-events.log" "${ports[@]}" > "$STATE/lb.log" 2>&1 &
  echo $! >> "$STATE/pids"
  : > "$STATE/users.env"
  for name in alice bob carol; do
    password="$(openssl rand -hex 12)"
    printf '%s\n' "$password" | "$BIN" user:create "$name" --password-stdin >/dev/null 2>&1
    echo "SUITE_USER_${name^^}=$name:$password" >> "$STATE/users.env"
  done
  psql $PG -d "$DB" -c "UPDATE users SET quota_bytes = ${CAROL_QUOTA_BYTES:-20971520} WHERE username = 'carol'" >/dev/null
  echo "url=http://host.docker.internal:$FRONT replicas=$REPLICAS state=$STATE"
  ;;
kill)
  kill -9 "$(cat "$STATE/pid$2")"
  ;;
revive)
  source "$STATE/env"
  port=$((FRONT + $2))
  SERVER_PORT="$port" nohup "$BIN" serve >> "$STATE/replica$2.log" 2>&1 &
  echo $! > "$STATE/pid$2"
  echo $! >> "$STATE/pids"
  ;;
rss)
  for i in $(seq 1 "$REPLICAS"); do
    pid="$(cat "$STATE/pid$i" 2>/dev/null || true)"
    echo "replica$i pid=$pid rss_kb=$(ps -o rss= -p "$pid" 2>/dev/null | tr -d ' ')"
  done
  ;;
stop)
  [[ -f "$STATE/pids" ]] && xargs kill < "$STATE/pids" 2>/dev/null || true
  sleep 1
  [[ -f "$STATE/db" ]] && psql $PG -d postgres -c "DROP DATABASE IF EXISTS \"$(cat "$STATE/db")\" WITH (FORCE)" >/dev/null || true
  rm -rf "$STATE"
  ;;
esac
