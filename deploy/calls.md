# Calls (a.cloud Meet)

Calls are off until a LiveKit server is configured. a.cloud has no media server of its own: it issues short-lived access tokens, and the browsers talk to LiveKit.

## Switch on

1. Run `deploy/setup.sh`. It writes `LIVEKIT_API_KEY` and `LIVEKIT_API_SECRET` to `deploy/.env` (the secret has 64 characters).
2. Add the public address of the signalling endpoint to `deploy/.env`, for example `LIVEKIT_URL=wss://meet.example.com` and, with Traefik, `LIVEKIT_HOST=meet.example.com`. Its DNS name must point to this machine.
3. Start with the profile and the extra file:

```
COMPOSE_PROFILES=calls COMPOSE_FILE=compose.yml:compose.calls.yml docker compose up -d
```

With Traefik, add `compose.traefik.yml` and `compose.calls.traefik.yml` to `COMPOSE_FILE`, separated by colons. Traefik then terminates TLS for `LIVEKIT_HOST` and forwards to port 7880.

Without `LIVEKIT_URL`, a.cloud starts as before and Meet is hidden everywhere. a.cloud refuses to start when `LIVEKIT_URL` is set but the key or secret is missing, the secret has fewer than 32 characters, or the URL does not start with `wss://` or `ws://`.

## Ports

| Port | Protocol | Published | Used for |
| --- | --- | --- | --- |
| 7880 | TCP | `127.0.0.1` only, behind the reverse proxy | signalling over WebSocket and the HTTP API |
| 7881 | TCP | yes | media over TCP when UDP is blocked |
| 7882 | UDP | yes | media (all participants share this one port) |
| 3478 | UDP | yes | TURN of LiveKit, for people behind strict firewalls |

Open 7881/tcp, 7882/udp and 3478/udp in the firewall of the host. LiveKit finds its public address through STUN (`use_external_ip`). TURN over TLS (5349) is not enabled; it needs a certificate for `LIVEKIT_TURN_DOMAIN` that is not part of this file.

## Settings

| Variable | Default | Meaning |
| --- | --- | --- |
| `LIVEKIT_URL` | empty (calls off) | public `wss://` address the browsers connect to |
| `LIVEKIT_API_KEY`, `LIVEKIT_API_SECRET` | from `setup.sh` | shared between a.cloud and LiveKit; a.cloud signs access tokens with the secret |
| `LIVEKIT_HOST` | none | DNS name for the Traefik router |
| `LIVEKIT_TURN_DOMAIN` | `ACLOUD_HOST` | domain TURN announces |
| `LIVEKIT_MAX_PARTICIPANTS` | 50 | people per room |
| `LIVEKIT_CPUS`, `LIVEKIT_MEMORY` | 2, 1g | container limits |

The pages with calls (`/meet/{code}`, `/chat` and `/chat/{room}`) set `Permissions-Policy` and `Content-Security-Policy` themselves; do not add a `Permissions-Policy` header at the reverse proxy.

## Calls in chat (MatrixRTC)

With calls switched on, a.cloud is also the MatrixRTC focus for Matrix clients such as Element Call, so no `lk-jwt-service` container is needed. `/.well-known/matrix/client` announces `<APP_URL>/livekit` as the LiveKit service, and `POST /livekit/sfu/get` hands a joined room member a short-lived token for that room's LiveKit room. It uses the same `LIVEKIT_URL`, `LIVEKIT_API_KEY` and `LIVEKIT_API_SECRET` as Meet. Without `LIVEKIT_URL` the well-known has no focus and the endpoint is a 404. The reverse proxy must pass `/livekit/` to a.cloud and must not add its own CORS headers there.

## Browser test

`server/resources/e2e/call.spec.ts` runs a call between two Chromium windows with generated camera, microphone and screen. It needs a LiveKit server and the test database, and is skipped without `LIVEKIT_URL`:

```
LIVEKIT_KEYS="e2ekey: e2esecret-e2esecret-e2esecret-e2esecret" livekit-server --bind 127.0.0.1 --node-ip 127.0.0.1
cd server
LIVEKIT_URL=ws://127.0.0.1:7880 LIVEKIT_API_KEY=e2ekey LIVEKIT_API_SECRET=e2esecret-e2esecret-e2esecret-e2esecret E2E_REAL=1 E2E_PORT=4020 pnpm exec playwright test call.spec.ts
```
