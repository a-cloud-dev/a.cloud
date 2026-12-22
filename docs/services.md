# Services: all in one, or only what you want

Wish of the owner, 2026-12-16: people either take everything or deploy single services on their own, preferably over a private Docker network.

One repository, one version, one release. A service that faces hostile input or can fail on its own runs in its own container.

| Service | Contains | Required | How to run it |
| --- | --- | --- | --- |
| cloud | sign-in, files, office editors, search, store, administration, the web interface, WebDAV, CalDAV, CardDAV, the Matrix server, MCP | yes | `deploy/compose.yml` |
| mail | our own SMTP and IMAP server, same image, own process (`mail:serve`), because it faces the internet | no | profile `mail` in `deploy/compose.yml`, `docs/mail.md` |
| calls | LiveKit with TURN | no | `deploy/compose.calls.yml`, `deploy/calls.md` |
| embed | embeddings and reranker for search | no | `deploy/compose.embed.yml`, `deploy/embed.md` |
| db | PostgreSQL | yes | `deploy/compose.yml` |

`COMPOSE_PROFILES` chooses the optional services. `deploy/docker-compose.enterprise.yml` and `deploy/helm` run the cloud image several times with different roles (`ACLOUD_ROLES`, `ACLOUD_ZONE`).

The private network is not the protection. Only the reverse proxy and what must be reachable from outside (mail ports, media ports of calls) is published.

## Not built

Pairing separate services with their own keys, a.cloud as OpenID Connect provider for its services, one event feed for account changes, and a version check between services.
