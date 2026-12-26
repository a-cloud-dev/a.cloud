# Services: all in one, or only what you want

Wish of the owner, 2026-12-16: people either take everything or deploy single services on their own, preferably over a private Docker network.

One repository, one version, one release. A service that faces hostile input or can fail on its own runs in its own container.

| Service | Contains | Required | How to run it |
| --- | --- | --- | --- |
| cloud | sign-in, files, search, store, administration, the web interface, WebDAV, MCP | yes | `deploy/compose.yml` |
| embed | embeddings and reranker for search | no | `deploy/compose.embed.yml`, `deploy/embed.md` |
| db | PostgreSQL | yes | `deploy/compose.yml` |

## Several servers: a trial, not for real data

`deploy/docker-compose.enterprise.yml` runs the cloud image several times with different roles: one for the apps in the open network, one for files, administration and apps in the internal one, one for search. Files go to S3, events over NATS. **Do not keep real data in it:** with files in S3 (`BLOB_BACKEND=s3`) these parts do not work yet, because they look for the file on the disk of the server:

- `backup:create` refuses: there is no backup.
- Search does not find the text inside files, only their names.
- Previews and the download of several files as a zip fail.

And in this setup:

- Create the bucket (`S3_BUCKET`, else `acloud-blobs`) yourself before the first upload.
- Add `S3_ACCESS_KEY` and `S3_SECRET_KEY` to the `deploy/.env` that `setup.sh` wrote, and `TRUSTED_PROXIES` with the address of your reverse proxy.
- A file must fit into `/data` of the server that receives it, 256 MB together with everything else there.
- Run one server for files, not several: the pieces of a large upload stay with the server that got them.
- Agents (`/mcp`) are not served, no service has the role `mcp`.

For real use take `deploy/compose.yml`.

The private network is not the protection. Only the reverse proxy is published.

## Not built

Pairing separate services with their own keys, a.cloud as OpenID Connect provider for its services, one event feed for account changes, and a version check between services.
