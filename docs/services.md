# Services: all in one, or only what you want

Wish of the owner, 2026-12-16: people either take everything or deploy single services on their own, preferably over a private Docker network.

One repository, one version, one release. A service that faces hostile input or can fail on its own runs in its own container.

| Service | Contains | Required | How to run it |
| --- | --- | --- | --- |
| cloud | sign-in, files, search, store, administration, the web interface, WebDAV, CalDAV, CardDAV, the Matrix server, MCP | yes | `deploy/compose.yml` |
| mail | our own SMTP and IMAP server, same image, own process (`mail:serve`), because it faces the internet | no | profile `mail` in `deploy/compose.yml`, `docs/mail.md` |
| calls | LiveKit with TURN | no | `deploy/compose.calls.yml`, `deploy/calls.md` |
| embed | embeddings and reranker for search | no | `deploy/compose.embed.yml`, `deploy/embed.md` |
| db | PostgreSQL | yes | `deploy/compose.yml` |

`COMPOSE_PROFILES` chooses the optional services. `deploy/docker-compose.enterprise.yml` and `deploy/helm` run the cloud image several times with different roles (`ACLOUD_ROLES`, `ACLOUD_ZONE`).

The private network is not the protection. Only the reverse proxy and what must be reachable from outside (mail ports, media ports of calls) is published.

## Connections to the database

What one process of the cloud opens at most, however many apps and permanent parts it runs:

| Used for | At most |
| --- | --- |
| Requests and jobs | 12 (`DB_MAX_CONNECTIONS`) |
| Sessions and the cache of the framework | 4 |
| Listeners, always open: events, sign-in with access rules, rights of plugins, chat | 4 |
| Migrations, stores of plugins, backup | 3 |
| All plugins together | 8 |
| **Together** | **31** |

Everything but the listeners is closed after 30 to 60 seconds without use. A ninth plugin connection takes the place of the one that was unused the longest, so more apps do not mean more connections. One app has at most four of the eight.

The process of the mail server opens its own `DB_MAX_CONNECTIONS` (8) and one more listener for IMAP.

`max_connections` of PostgreSQL has to be larger than the sum over all processes, plus a few for backups and `psql`. The image sets 100 (`PG_MAX_CONNECTIONS`), of which PostgreSQL keeps 3 for administrators: enough for three replicas, or for one with the mail server and a lot of room. A full pool lets the next one wait and then answers "busy", a full PostgreSQL refuses new connections.

A listener that loses its connection assumes that it missed something: it drops what it kept and reads again. Until it hears again, access rules are kept for two seconds at most.

## Not built

Pairing separate services with their own keys, a.cloud as OpenID Connect provider for its services, one event feed for account changes, and a version check between services.
