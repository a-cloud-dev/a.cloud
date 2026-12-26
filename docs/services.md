# Services: all in one, or only what you want

Wish of the owner, 2026-12-16: people either take everything or deploy single services on their own, preferably over a private Docker network.

One repository, one version, one release. A service that faces hostile input or can fail on its own runs in its own container.

| Service | Contains | Required | How to run it |
| --- | --- | --- | --- |
| cloud | sign-in, files, search, store, administration, the web interface, WebDAV, MCP | yes | `deploy/compose.yml` |
| embed | embeddings and reranker for search | no | `deploy/compose.embed.yml`, `deploy/embed.md` |
| db | PostgreSQL | yes | `deploy/compose.yml` |

`deploy/docker-compose.enterprise.yml` and `deploy/helm` run the cloud image several times with different roles (`ACLOUD_ROLES`, `ACLOUD_ZONE`). Both need an S3 bucket that exists already: a.cloud does not create it. The Compose file publishes one port for each of its two web services, so each runs once; set `TRUSTED_PROXIES` to the address of the reverse proxy in front of them.

The private network is not the protection. Only the reverse proxy is published.

## Not built

Pairing separate services with their own keys, a.cloud as OpenID Connect provider for its services, one event feed for account changes, and a version check between services.
