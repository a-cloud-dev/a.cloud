# Services: all in one, or only what you want

One repository, one version, one release. A service that faces hostile input or can fail on its own runs in its own container.

| Service | Contains | Required | How to run it |
| --- | --- | --- | --- |
| cloud | sign-in, files, search, store, administration, the web interface, WebDAV, MCP | yes | `deploy/compose.yml` |
| embed | embeddings and reranker for search | no | `deploy/compose.embed.yml`, `deploy/embed.md` |
| db | PostgreSQL | yes | `deploy/compose.yml` |

## How the containers are set up

The server listens on port 8080 inside its container and is published on `127.0.0.1` only. The database is never published; it lives on an internal network. The root filesystem is read-only, the server runs as a user without rights and drops all capabilities; the database keeps the five it needs to start.

## Several copies of the server on one machine

Sessions and the cache live in PostgreSQL, so several replicas can share one database. They also need the same `/data` and the same `APP_KEY`:

```sh
docker compose -f deploy/compose.yml -f deploy/compose.traefik.yml up -d --scale acloud=3
```

With the default named volume that works on one host. Across hosts, mount a shared file system at `/data`. Three replicas need [more database connections](#connections-to-the-database) than `compose.yml` allows.

Traefik speaks HTTP/1.1 to a.cloud. `ACLOUD_BACKEND_SCHEME=h2c` in `deploy/.env` switches to HTTP/2 without encryption, which was slower for large files when it was measured. The Traefik file sets no limit for the size of a request.

## Several servers with different roles: a trial, not for real data

`deploy/docker-compose.enterprise.yml` runs the cloud image several times with different roles: one for the apps in the open network, one for files, administration and apps in the internal one, one for search. Files go to S3, events over NATS. **Do not keep real data in it:** the servers of this file have not been tried together, and its S3 server keeps every file once, on one disk.

Files in S3 (`BLOB_BACKEND=s3`) are proved with one server of Garage 2.6.0, tried on 28 December 2026. Files go in whole and in parts and come back byte for byte, also in ranges. A lost answer, a wrong key and a wrong bucket do no harm, and unfinished uploads are removed. One a.cloud took files of 47 MB, served them, and left nothing in the bucket after they were deleted. Amazon S3, MinIO and Ceph have not been tried, nor a Garage of several servers, larger files or a long run.

Against a stand-in only, search inside files, previews, the download of several files as a zip, backup and restore work. Downloads, zips, backups and the text of plain files are read straight from the store. Previews and the text of PDF and office files need the file on the disk of the server, so a.cloud fetches it and keeps the copy in `/data/copies`. It keeps up to `S3_COPY_BYTES` of them, here 32 MB, a quarter of the smallest `/data`. A single file larger than that is still fetched whole and removed right after use, so it needs that much free room in `/data`: one that does not fit gets no preview and no search of its text.

Start it with a project name of its own. Otherwise the name in the `deploy/.env` of `setup.sh` counts, and it takes over the containers of `deploy/compose.yml`:

```sh
docker compose -p acloud-enterprise -f deploy/docker-compose.enterprise.yml up -d
```

And in this setup:

- The S3 server is one [Garage](https://garagehq.deuxfleurs.fr), which creates its key and its bucket (`S3_BUCKET`, else `acloud-blobs`) at the first start and keeps everything in one volume on this machine, without a second copy.
- `EVENT_BUS_URL` names the NATS server: `nats://` or `tls://`, with a login if it needs one (`nats://name:password@host:4222`). After a lost connection a.cloud connects again by itself and brings every server up to date. `NATS_ADDRESS=host:4222 NATS_LOGIN=name:password cargo test -p acloud-core --test it real_nats -- --ignored` tries it against a real server; it passed with NATS 2.11.
- a.cloud talks to S3 with `aws-sdk-s3` itself, because the storage of the framework sends a file only whole in parts of 8 MiB, cannot copy in parts and cannot list unfinished uploads.
- It uses only the endpoint and keys set here, no proxy and no credentials from the machine. A request that fails is sent up to three times in all, but nothing waits longer than 60 seconds without a byte moving. Checksum headers that some other S3 servers refuse are not sent; each body is signed with its SHA-256 instead.
- An `S3_ENDPOINT` with `http://` is refused at the start unless `S3_ALLOW_HTTP=true` says that the store is on a network of your own.
- With `https://` in `S3_ENDPOINT`, a certificate the machine does not trust is refused. For a certificate of your own, let `SSL_CERT_FILE` name a file with the authorities to trust.
- Add four secrets to the `deploy/.env` that `setup.sh` wrote: `S3_ACCESS_KEY` (`GK` and the output of `openssl rand -hex 12`), `S3_SECRET_KEY`, `GARAGE_RPC_SECRET` and `NATS_PASSWORD`, the password of the event bus (each `openssl rand -hex 32`). Add also `TRUSTED_PROXIES` with the address of your reverse proxy.
- A file passes through `/data` of the server that receives it in parts of 64 MB, larger ones only above 156 GB. `S3_PART_BYTES` sets the size, 5 MB at least; here it is 8 MB.
- Not all uploads get a part at once. If `S3_PARTS_AT_ONCE` is not set, as many parts fit as half of the free room in `/data` holds at the start, between 4 and 256. Here it is 8, and 16 on the internal server. One person has at most a quarter of them; the others wait, nobody is refused. A file that ends within a sixty-fourth of a part does not wait.
- A file has at most 10,000 parts, and parts grow up to the share of one person. So a file can have about 214 GB on the internal server here and 136 GB on the public one, and at least 625 GB with parts of 64 MB.
- An upload whose bytes stop for `SERVER_IDLE_TIMEOUT` (75 seconds) is ended and gives its part back. The same happens to one that sends less than 1 KB a second over twice that time; only the time in which the server waits for bytes counts.
- The pieces of a large upload lie in S3, so any server for files can take the next one. Several servers for files at once have not been tried as a whole; run one.
- Agents (`/mcp`) are not served, no service has the role `mcp`.

For real use take `deploy/compose.yml`.

Both web servers listen on `127.0.0.1` only: the one for the open network on port 8080, so stop `deploy/compose.yml` first or change its `HTTP_PORT`, the internal one on 8443. Put your reverse proxy before them, or give `PUBLIC_HTTP_BIND` and `VPN_HTTP_BIND` the address of the network each of them belongs to. The private network is not the protection.

### Settings of a single process

`deploy/compose.yml` needs none of these. They are for a Compose file of your own.

| Setting | Without it | Meaning |
| --- | --- | --- |
| `ACLOUD_ROLES` | `all` | what the process does, separated by commas: `files`, `dav`, `admin`, `ai`, `mcp`, `plugins`, `worker-search`, `worker-storage` |
| `ACLOUD_ZONE` | none | the network zone every request to this process counts for |
| `ACLOUD_ZONE_HEADER` | `x-acloud-zone` | the header in which a trusted proxy names the zone |
| `DATA_DIR` | must be set | the folder for files, pieces of uploads and prepared apps |
| `SWEEP_INTERVAL_SECONDS` | `3600` | how often files, versions and uploads nobody needs are removed |

### Tests against a real S3 server

They are ignored without one. With an address and keys in the environment they write below a prefix of their own and remove it again. With Garage:

```sh
export S3_ENDPOINT=http://localhost:13900 S3_BUCKET=acloud-real S3_REGION=us-east-1
export S3_ACCESS_KEY=GK$(openssl rand -hex 12) S3_SECRET_KEY=$(openssl rand -hex 32) GARAGE_RPC_SECRET=$(openssl rand -hex 32)
docker compose -f crates/s3/tests/garage/compose.yml up -d --wait
cargo test -p acloud-s3 --test wire -- --include-ignored
cargo test -p acloud --test suite -- --include-ignored s3_real
docker compose -f crates/s3/tests/garage/compose.yml down -v
```

The second one starts the server and needs `DATABASE_URL`. For another S3 server set only the five `S3_` variables; the bucket must exist. `a_bucket_in_the_host_name_serves_the_same` fails on a server that takes the bucket only in the path; a.cloud does so unless `S3_FORCE_PATH_STYLE` is `false`.

## Connections to the database

What one process of the cloud opens at most, however many apps and permanent parts it runs:

| Used for | At most |
| --- | --- |
| Requests and jobs | 12 (`DB_MAX_CONNECTIONS`) |
| Sessions and the cache of the framework | 4 |
| Listeners, always open: events, rights | 2 |
| Migrations and stores of plugins | 4 |
| Clearing files nobody uses | 2 |
| All plugins together | 8 |
| **Together** | **32** |

Everything but the listeners is closed after 30 to 60 seconds without use. A ninth plugin connection takes the place of the one that was unused the longest, so more apps do not mean more connections. One app has at most four of the eight.

`max_connections` of PostgreSQL has to be larger than the sum over all processes, plus a few for backups and `psql`. The image sets 100 (`PG_MAX_CONNECTIONS`), of which PostgreSQL keeps 3 for administrators: enough for two replicas. Three need `PG_MAX_CONNECTIONS=110`. `docker-compose.enterprise.yml` starts five processes and sets 180. A process that could open more than PostgreSQL accepts does not start and says both numbers. It knows only its own sum: with several processes, multiply it yourself. A full pool lets the next one wait and then answers "busy", a full PostgreSQL refuses new connections.

A listener that loses its connection assumes that it missed something: it drops what it kept and reads again. Nothing depends on a notice for security: a right that was taken away is gone on every server after 4 seconds at most (`platform-2/fast-calls.md`).

## Not built

Pairing separate services with their own keys, a.cloud as OpenID Connect provider for its services, one event feed for account changes, and a version check between services.
