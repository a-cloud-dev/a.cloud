#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
PROJECT=acloud-conformance
PORT="${ACLOUD_PORT:-18080}"
PG_HOST=127.0.0.1
PG_PORT=5499
PG_USER=acloud
STAMP="$(date +%Y%m%d%H%M%S)"
DB="acloud_conformance_${STAMP}"
RUN_ROOT="${CONFORMANCE_RUN_DIR:-/private/tmp/claude-501/s/062253498150/scratchpad/run}"
RUN_DIR="$RUN_ROOT/ours-${STAMP}"
export CARGO_TARGET_DIR="$ROOT/target/conformance"
export COMPOSE_PROJECT_NAME="$PROJECT"
SUITE_SCENARIOS="$(IFS=,; echo "$*")"
export SUITE_SCENARIOS
mkdir -p "$RUN_DIR/data" "$HERE/artifacts"

if [[ "${BUILD:-0}" == "1" ]]; then
  (cd "$ROOT" && cargo build -p acloud -j 4)
  mkdir -p "$RUN_ROOT/bin"
  cp "$CARGO_TARGET_DIR/debug/acloud" "$RUN_ROOT/bin/acloud-snapshot"
fi
BIN="${ACLOUD_BIN:-$RUN_ROOT/bin/acloud-snapshot}"

psql -h "$PG_HOST" -p "$PG_PORT" -U "$PG_USER" -d postgres -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"$DB\""

SERVER_PID=""
cleanup() {
  [[ -n "$SERVER_PID" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "$SERVER_PID" ]] && wait "$SERVER_PID" 2>/dev/null || true
  psql -h "$PG_HOST" -p "$PG_PORT" -U "$PG_USER" -d postgres -c "DROP DATABASE IF EXISTS \"$DB\" WITH (FORCE)" >/dev/null 2>&1 || true
}
trap cleanup EXIT

export DATABASE_URL="postgres://${PG_USER}@${PG_HOST}:${PG_PORT}/${DB}"
export DATA_DIR="$RUN_DIR/data"
export APP_URL="http://host.docker.internal:${PORT}"
export SERVER_HOST=0.0.0.0
export SERVER_PORT="$PORT"

"$BIN" serve > "$RUN_DIR/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 1 120); do
  if curl -fs -H "Host: host.docker.internal:${PORT}" "http://127.0.0.1:${PORT}/status.php" >/dev/null 2>&1; then break; fi
  if ! kill -0 "$SERVER_PID" 2>/dev/null; then echo "server exited early:" >&2; tail -30 "$RUN_DIR/server.log" >&2; exit 3; fi
  sleep 1
done
curl -fs -H "Host: host.docker.internal:${PORT}" "http://127.0.0.1:${PORT}/status.php" >/dev/null || { echo "server did not come up" >&2; tail -30 "$RUN_DIR/server.log" >&2; exit 3; }

make_user() {
  local name="$1" password
  password="$(openssl rand -hex 12)"
  printf '%s\n' "$password" | "$BIN" user:create "$name" --password-stdin ${2:-} >/dev/null
  echo "$name:$password"
}
export SUITE_USER_ALICE="$(make_user alice --admin)"
export SUITE_USER_BOB="$(make_user bob)"
export SUITE_USER_CAROL="$(make_user carol)"
QUOTA_BYTES="${CAROL_QUOTA_BYTES:-20971520}"
psql -h "$PG_HOST" -p "$PG_PORT" -U "$PG_USER" -d "$DB" -c "UPDATE users SET quota_bytes = ${QUOTA_BYTES} WHERE username = 'carol'" >/dev/null
export ACLOUD_PORT="$PORT"

status=0
IMAGE="${DESKTOP_IMAGE:-acloud-conformance-desktop-ours}"
TARGET_NAME="${TARGET_NAME:-ours}"
if [[ -z "${DESKTOP_IMAGE:-}" ]]; then docker build -q -t "$IMAGE" "$HERE/desktop" >/dev/null; fi
docker run --rm --name "acloud-conformance-ours-run" --add-host host.docker.internal:host-gateway \
  -e SUITE_USER_ALICE -e SUITE_USER_BOB -e SUITE_USER_CAROL -e SUITE_SCENARIOS \
  -v "$HERE/artifacts:/out" -v "$HERE/desktop/suite:/app/suite:ro" "$IMAGE" \
  --target "$TARGET_NAME" --base-url "http://host.docker.internal:${PORT}" --provision env 2>&1 | tee "$HERE/artifacts/$TARGET_NAME.log" || status=$?
cp "$RUN_DIR/server.log" "$HERE/artifacts/ours-server.log" 2>/dev/null || true
exit "$status"
