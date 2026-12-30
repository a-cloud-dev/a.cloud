#!/usr/bin/env bash
set -uo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
RUN_ROOT="${CONFORMANCE_RUN_DIR:-/private/tmp/claude-501/s/062253498150/scratchpad/run}"
MINUTES="${MINUTES:-60}"
OUT="$HERE/artifacts/soak-demo"
WORK="$RUN_ROOT/soak-work"
mkdir -p "$OUT" "$WORK"
REPLICAS=(acloud-demo-acloud-1 acloud-demo-acloud-2 acloud-demo-acloud-3)
KILLED=acloud-demo-acloud-2
stamp() { date +%H:%M:%S; }
event() { echo "$(stamp) $*" >> "$OUT/events.txt"; }
memory() { echo "$(stamp) $1 $(docker stats --no-stream --format '{{.Name}} {{.MemUsage}}' "${REPLICAS[@]}" 2>&1 | tr '\n' ';')" >> "$OUT/memory.txt"; }

if [[ "${RESUME:-0}" != "1" ]]; then
  rm -rf "$OUT"/* "$WORK"/*
  PW="$(openssl rand -hex 12)"
  USER="soakrun$(date +%H%M)"
  printf '%s\n' "$PW" | docker exec -i acloud-demo-acloud-1 /app/acloud user:create "$USER" --password-stdin >/dev/null 2>&1
  echo "$USER:$PW" > "$RUN_ROOT/soak-user"
  memory start
  : > "$OUT/events.txt"
fi
CRED="$(cat "$RUN_ROOT/soak-user")"
USER="${CRED%%:*}"
PW="${CRED#*:}"
TIP="$(docker inspect -f '{{index .NetworkSettings.Networks "traefik-demo" "IPAddress"}}' acloud-demo-traefik-1)"

docker rm -f acloud-conformance-soak >/dev/null 2>&1 || true
docker run -d --name acloud-conformance-soak --restart unless-stopped --network traefik-demo --add-host "acloud.localhost:$TIP" \
  -e SUITE_UPSTREAM_TLS=1 -e SUITE_NO_BODIES=1 \
  -v "$HERE/desktop/suite:/app/suite:ro" -v "$HERE/tools:/tools:ro" -v "$OUT:/out" -v "$WORK:/work" \
  --entrypoint python3 acloud-conformance-desktop-v35soak -u /tools/soak.py \
  --base-url https://acloud.localhost:8443 --user "$USER" --password "$PW" --minutes "$MINUTES" --work /work --out /out/soak.json >/dev/null
event "soak container started (user $USER, $MINUTES min)"

start=$SECONDS
kills=0
mid_done=0
last_mem=$SECONDS
while true; do
  state="$(docker inspect -f '{{.State.Status}} {{.State.ExitCode}}' acloud-conformance-soak 2>/dev/null || echo unknown)"
  if grep -q '"problems"' "$OUT/soak.log" 2>/dev/null; then break; fi
  elapsed=$(( (SECONDS - start) / 60 ))
  if (( kills == 0 && elapsed >= MINUTES * 30 / 100 )); then
    docker kill "$KILLED" >/dev/null 2>&1; event "docker kill $KILLED"
    sleep 45
    docker start "$KILLED" >/dev/null 2>&1; event "docker start $KILLED"
    kills=1
  fi
  if (( mid_done == 0 && elapsed >= MINUTES / 2 )); then memory middle; mid_done=1; fi
  if (( kills == 1 && elapsed >= MINUTES * 65 / 100 )); then
    docker kill "$KILLED" >/dev/null 2>&1; event "docker kill $KILLED again"
    sleep 45
    docker start "$KILLED" >/dev/null 2>&1; event "docker start $KILLED again"
    kills=2
  fi
  if (( SECONDS - last_mem >= 300 )); then memory sample; last_mem=$SECONDS; fi
  sleep 15
done
memory end
docker stop acloud-conformance-soak >/dev/null 2>&1 || true
docker logs acloud-conformance-soak > "$OUT/soak-container.log" 2>&1 || true
for r in "${REPLICAS[@]}"; do docker logs "$r" 2>&1 | grep -iE " (5[0-9][0-9]) |error|panic" | tail -50 > "$OUT/$r.errors.log" || true; done
event "soak finished"
