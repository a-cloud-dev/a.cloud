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
- The pieces of a large upload lie in S3, so any server for files can take the next one. Several servers for files at once have not been tried as a whole; run one. The proof for it is `cargo xtask cluster` (`cluster-proof.md`).
- Agents (`/mcp`) are not served, no service has the role `mcp`.

For real use take `deploy/compose.yml`.

Both web servers listen on `127.0.0.1` only: the one for the open network on port 8080, so stop `deploy/compose.yml` first or change its `HTTP_PORT`, the internal one on 8443. Put your reverse proxy before them, or give `PUBLIC_HTTP_BIND` and `VPN_HTTP_BIND` the address of the network each of them belongs to. The private network is not the protection.

### Settings of a single process

`deploy/compose.yml` needs none of these. They are for a Compose file of your own.

| Setting | Without it | Meaning |
| --- | --- | --- |
| `ACLOUD_ROLES` | `all` | what the process does, separated by commas: `files`, `dav`, `admin`, `ai`, `mcp`, `plugins`, `worker-search`, `worker-storage` |
| `ACLOUD_POOL` | none | the pool whose apps this process works for, see [Pools](#pools-named-apps-on-named-servers-a-trial) |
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
| Sign of life, always open | 1 |
| Migrations and stores of plugins | 4 |
| Clearing files nobody uses | 2 |
| All plugins together | 8 |
| **Together** | **33** |

Everything but the listeners and the sign of life is closed after 30 to 60 seconds without use. A ninth plugin connection takes the place of the one that was unused the longest, so more apps do not mean more connections. One app has at most four of the eight, on a server of its own [pool](#pools-named-apps-on-named-servers-a-trial) up to all eight, as long as all servers together stay within the limit below.

One limit is set for eight servers: PostgreSQL gives the login of an app at most 32 connections, four for each server. From nine servers on, an app that uses all of them on every server is refused its queries. The cure for now is not to run more than eight servers on one database.

`max_connections` of PostgreSQL has to be larger than the sum over all processes, plus a few for backups and `psql`. The image sets 100 (`PG_MAX_CONNECTIONS`), of which PostgreSQL keeps 3 for administrators: enough for two replicas. Three need `PG_MAX_CONNECTIONS=110`. `docker-compose.enterprise.yml` starts five processes and sets 180. The servers count together: one that starts beside others takes what they leave, with at least 4 connections for requests, and says so. If even that does not fit, it does not start and names both numbers. It keeps its size until its next start. The page Health in the administration shows the sum. A server that died still counts for 15 seconds; a new one waits that long before it takes less. A full pool lets the next one wait and then answers "busy", a full PostgreSQL refuses new connections.

A listener that loses its connection assumes that it missed something: it drops what it kept and reads again. Nothing depends on a notice for security: a right that was taken away is gone on every server after 4 seconds at most (`platform-2/fast-calls.md`).

## Servers that run

*Available since a.cloud 0.8.5.*

Each server writes a line into the table `cloud_servers` when it joins and again every 5 seconds: name, version, zone, where its files lie and how many connections to the database it may open. All times are those of the database. This has a connection of its own, so a server whose connections are all busy still counts as running. Who was not seen for 15 seconds does not count as running, after 40 seconds its line is deleted and the jobs, messages and search entries it had taken are free for the others at once. A server that is told to stop gives back its jobs and search entries itself and finishes the message it is sending. Only a server that itself was steady for 15 seconds judges others, so nobody is declared dead because the database was away. If the clock of the database was set back, lines from the future do not count and are deleted.

Servers that run side by side need the same files. With `BLOB_BACKEND=local` each has its own disk, so a second one is refused with a sentence that says so, unless both use the same `DATA_DIR`.

A server opens its port only when its apps run. When it is told to stop while others run, it first answers `/up` with 503 for 5 seconds and goes on serving, then takes no new connections, finishes the running requests and stops. A server alone stops at once.

### Pools: named apps on named servers: a trial

**A trial, like several servers at all:** it was tried with two servers in one test process, never with containers.

A pool is a name for servers that do the work of some apps, so that a busy app does not hold up the others. Give a server `ACLOUD_POOL=chat`. A server without the setting is a general one. A pool is made in the file of the command line, and an app is put into it there, see [Pools of servers](apps-from-a-file.md#pools-of-servers-a-trial). There is no page for it yet. No server starts by itself: `servers` in the file is the number you want, and `acloud plan` says how many of them run.

- **Work** means jobs, events, webhooks and schedules. The servers of a pool do that of its apps and nothing else: the general servers do the rest, and the search index, letters and the clearing of files too.
- **Pages and calls** are answered by every server, for all apps. Only what stands in front decides where a visitor goes. So send the paths of the app to its pool and those of all other apps elsewhere: the apps of a pool may fill its servers, and then the page of another app can be refused there.
- **Ports of an app** (mail programs, for example) are open on the servers of its pool only, so the port forwarding must point there. **Forward a port only to servers that hold it:** a server with `ACLOUD_POOL` keeps the ports of all apps outside its pool closed and runs none of their permanent parts, also when the name in `ACLOUD_POOL` is misspelled. The other servers let go of a port once the pool has it open, and give the connections that are left 10 seconds; programs then connect again. If the pool does not have it open for 30 seconds, because it is gone or because the port cannot be opened there, the general servers open it until the pool has it again. If no general server lives, the servers of other pools do. The connections one app may hold are divided among the servers that hold its ports. An app that is newly put into a pool or switched on may be open on both sides for some seconds. Two servers on one machine cannot hand a port to each other while both use the same address: give each its own with `PLUGIN_PORTS_HOST`.
- **A pool that is silent for 30 seconds** loses its work to the general servers until it is back. A shorter restart moves nothing, so its new jobs wait that long. If no general server lives, the servers of pools do everything.
- **Work that has waited for 60 seconds** is helped with: each general server takes one piece of it at a time, whether the pool is stuck or healthy and only full. Work asked for again under the same key keeps its age. A job that is put off to a later time counts from that time.
- **A name that does not exist, or a pool without apps,** gets no work and opens no ports as long as another server does. The server says so in its log and answers pages.
- **On its own server** an app may use all of it: all calls and their memory, 16 jobs at once on each server of the pool (shared if the pool has several apps) instead of 4 over all servers together, and more connections to the database. What an app may sign and tell is divided evenly among all running servers, as without pools, because pages are answered everywhere.
- **Taking an app out of a pool** is open to whoever may change the app, also when the pool belongs to a file. That protects the pool itself and what comes in.

A pool is about load, not about safety. Each server holds the same keys and the same password of the database, and can run every app.

### Updating several servers

One server alone needs none of this. With several, two things have to be right, or visitors get errors while a server stops:

- What stands in front asks each server for `/up` at least every 2 seconds and sends nobody to one that does not answer 200.
- Whatever stops a server waits 40 seconds before it ends it by force: 5 for the notice, up to 20 for running requests (`SERVER_SHUTDOWN_TIMEOUT`), the rest for closing. The Compose files here say so with `stop_grace_period: 40s`.

In a Traefik file:

```yaml
http:
  services:
    acloud:
      loadBalancer:
        healthCheck:
          path: /up
          hostname: cloud.example.com
          interval: 2s
          timeout: 2s
        servers:
          - url: http://server-1:8080
          - url: http://server-2:8080
```

`hostname` is the host name of `APP_URL`. Then replace one server after the other and go on when the new one answers `/up` with 200.

## Two versions side by side

*Available since a.cloud 0.8.5.*

A new server changes the tables at its start while earlier servers still run. Each step in `crates/core/migrations` from 1520 on says in its file name whether they bear it: `1540_one_more_table_bears_0_9_0.sql` leaves everything that 0.9.0 reads and writes as it is and names the oldest release that can go on beside it, `1550_a_table_is_gone_needs_all_servers_new.sql` does not. An earlier server starts on a newer database only if every step it does not know bears its version; otherwise it says so and changes nothing. A test refuses a step that says neither.

**The update from 0.8.4 stops all servers once.** 0.8.4 does not know these names: a running one goes on, but one that restarts on the newer database refuses with "migration 1520 was previously applied but is missing". So stop all servers, start one of the new version, wait until `/up` answers 200, then start the others. From the next version on, one server after the other can be replaced as long as no step needs all servers new.

A page of one version asks for scripts, styles and fonts that only this version has. Each server puts its own into the table `page_files` before it takes requests, and answers from there for names it does not have itself. A version nobody runs is forgotten after 7 days, so a tab that was open during an update goes on too. The table is not part of a backup.

## Not built

Pairing separate services with their own keys, a.cloud as OpenID Connect provider for its services, one event feed for account changes, and a version check between services.
