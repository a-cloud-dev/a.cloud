[![a.cloud — Your team’s workspace. Your server. Watch the 48-second product film.](site/media/readme.webp)](https://a-cloud-dev.github.io/a.cloud/#film)

<p align="center">
  <strong>Your files and your team on your own server.</strong><br>
  Open-source files, search and apps from a store. Built with Rust and PostgreSQL.
</p>

<p align="center">
  <a href="https://a-cloud-dev.github.io/a.cloud/#tour"><strong>Try the interactive demo ↗</strong></a> &nbsp; · &nbsp;
  <a href="#quick-start"><strong>Run with Docker</strong></a> &nbsp; · &nbsp;
  <a href="https://a-cloud-dev.github.io/a.cloud/docs.html">Documentation</a> &nbsp; · &nbsp;
  <a href="https://github.com/a-cloud-dev/a.cloud/releases">Releases</a> &nbsp; · &nbsp;
  <a href="LICENSE">AGPL-3.0</a>
</p>

**Keep your existing clients.** Connect [Nextcloud sync apps](https://a-cloud-dev.github.io/a.cloud/docs.html#nextcloud) or mount files over WebDAV. External agents can connect through [MCP](https://a-cloud-dev.github.io/a.cloud/docs.html#agents).

**Apps as plugins.** The source on `main` no longer has built-in web pages for wiki, projects, calendar, contacts, chat, meetings or mail, and no editors for documents, spreadsheets, presentations or PDFs. They come back as plugins from the store. The online demo, the film and release 0.5.1 still show the earlier built-in pages and editors.

> [!NOTE]
> a.cloud is pre-1.0. Try sample files and test your backups before moving a team. Read the [known limits](https://a-cloud-dev.github.io/a.cloud/docs.html#limits) first.

## Quick start

You'll need Git and Docker with Compose v2. The default configuration gives the app and PostgreSQL 1 GB of memory each. Adjust `ACLOUD_MEMORY` and `DB_MEMORY` to change those limits. See [database tuning](docs/database-image.md).

Run these commands in a new directory.

```sh
git clone --depth 1 --branch v0.5.1 https://github.com/a-cloud-dev/a.cloud.git
cd a.cloud
deploy/setup.sh http://localhost:8080
printf 'MAIL_HOSTNAME=localhost\nACLOUD_VERSION=0.5.1\n' >> deploy/.env
docker compose -f deploy/compose.yml up -d
```

`setup.sh` writes `deploy/.env` with mode 0600 and generates the database password and the `APP_KEY`. It never overwrites a value that is already there. Compose pulls the published images `ghcr.io/henryschwerdt/a.cloud` and `ghcr.io/henryschwerdt/a.cloud-db` for `linux/amd64` and `linux/arm64`. The commands above pin both images to `0.5.1`.

Set `APP_URL` to your public HTTPS address before serving other users.

When `docker compose -f deploy/compose.yml ps` shows `acloud` as healthy, open http://localhost:8080. The first page creates the first administrator. Or from the command line, in a terminal (the command asks for the password and cannot read it from a pipe):

```sh
docker compose -f deploy/compose.yml exec acloud /app/acloud user:create admin --admin
```

[Configure HTTPS](https://a-cloud-dev.github.io/a.cloud/docs.html#traefik) · [Connect a client](#connecting-nextcloud-clients) · [Back up your data](#backup-and-restore) · [Upgrade](https://a-cloud-dev.github.io/a.cloud/docs.html#upgrade) · [Explore the feature map](docs/feature-map.toml)

<details>
<summary><strong>Networking, smoke tests and replicas</strong></summary>

The server listens on `0.0.0.0:8080` inside the container and is published on `127.0.0.1:8080` only. The database is never published; it lives on an internal network. The root filesystem is read-only, all capabilities are dropped, and the container runs as a non-root user.

To check the installation from the outside: `cargo xtask smoke http://localhost:8080` (needs a Rust toolchain) signs in, uploads, downloads, shares and connects a client the way the Nextcloud app does.

Settings the server reads: `DATABASE_URL`, `DATA_DIR`, `APP_URL`, `APP_KEY`, `TRUSTED_PROXIES`, `PRODUCT_NAME`, `SOURCE_URL`, `DB_MAX_CONNECTIONS`. If you run a changed version, set `SOURCE_URL` to the address of your source code: the page "About a.cloud" links to it, as section 13 of the AGPL asks. Sessions and the cache live in PostgreSQL, so several replicas can share one database. Replicas also need the same `DATA_DIR` and the same `APP_KEY`.

The server uses the login in `DATABASE_URL` to install, migrate, back up and restore. For everything else it creates a second login that may only read and change rows of its own tables and cannot reach the tables of plugins. Its password comes from `APP_KEY`, so there is nothing to set. This needs a database superuser, as in `compose.yml`. With a plain login the server starts, says once that the second login is missing, and plugins cannot store data.

```sh
docker compose -f deploy/compose.yml -f deploy/compose.traefik.yml up -d --scale acloud=3
```

With the default named volume that works on one host. Across hosts, mount a shared file system at `/data`. Three replicas need more database connections than the 100 of `compose.yml`: `docs/services.md` has the numbers.

</details>

### Building the images yourself

Only for development. `deploy/compose.build.yml` adds the source builds and names the results `acloud:local` and `acloud-db:local`:

```sh
docker compose -f deploy/compose.yml -f deploy/compose.build.yml up -d --build
```

The server build needs about 2 GB of free memory per compiler job (`ACLOUD_BUILD_JOBS`, 4 by default). The release image workflows (`.github/workflows/image.yml` and `db-image.yml`) do not run while GitHub Actions is switched off, so pushing a version tag currently publishes nothing (see `docs/ci.md`).

### Licences

a.cloud is AGPL-3.0-or-later, see `LICENSE` and `NOTICE`. `THIRD-PARTY-LICENCES.txt` holds the licence texts of all foreign software in the images and goes into each of them; the page "About a.cloud" links to it. After a change of a lock file run `cargo xtask licences` and commit the file, `cargo xtask verify` says when it no longer fits. What no lock file knows stands in `vendor/acloud-licences/data/list.toml`, a copy of the same crate in the SDK.

A signed-in person also finds there the texts packed with each app they may open.

The embed image is not published yet, the reason stands there at `held`. Built at home, it links the ONNX Runtime itself.

Known about two parts:

- `hayro-font` 0.6.0 reads fonts in PDF files. Its package says MIT OR Apache-2.0 and does not say where its tables come from. `glyph_names.rs` has all 4281 names of the Adobe Glyph List (BSD-3-Clause, the text is in the file) and 127 more, `tex_glyph_names.rs` has 282 names, `metrics.rs` has the widths of the 14 standard fonts. The origin of the 127, the 282 and the widths is not known.
- The database image stands on the PostgreSQL image on Alpine Linux, see `docs/database-image.md`.

### Sending mail

The server sends no mail on its own. Under Administration → Outgoing mail an administrator enters an existing mail server, for example Amazon SES, Brevo or the one of the organisation. Apps send invitations and messages through it.

## Backup and restore

`backup:create` writes a consistent copy of the database and every stored file into a new directory while the server keeps running. It reads one database snapshot, verifies each file by its hash while copying, writes a manifest with a checksum per table, and holds the hourly blob sweep off until it is done. `backup:restore` loads such a directory into an empty, migrated instance, checks every checksum first and changes nothing if one is wrong.

To make a second instance, use `backup:restore` as well, not a raw copy of the database (`pg_dump`, `CREATE DATABASE ... TEMPLATE`) on the same PostgreSQL server: a raw copy shares the database roles of the apps with its original, and removing an app's data in one takes the role from the other. Restore gives them new names.

The backup holds password hashes, secrets and all files. The command creates the directory with mode 0700 and everything inside with 0600; keep it private and store it encrypted.

The application key encrypts the two-factor and single sign-on secrets in the database. With the Docker setup `APP_KEY` comes from `deploy/.env`, so it is not part of the backup (the manifest records only a fingerprint). Keep `deploy/.env` safe: restore refuses a target whose `APP_KEY` has another fingerprint. Without `APP_KEY` in the environment the key lives in `DATA_DIR/app.key` and is copied into the backup as `app.key` (mode 0600), then put back on restore.

Create a directory the container user (uid 65532) may write to, and run the command in a one-off container that mounts it:

```sh
sudo install -d -m 0700 -o 65532 -g 65532 /srv/acloud-backups
docker compose -f deploy/compose.yml run --rm -v /srv/acloud-backups:/backups acloud \
  backup:create /backups/$(date +%Y-%m-%d-%H%M)
```

Run that nightly from cron on the Docker host:

```cron
15 2 * * * cd /opt/acloud && docker compose -f deploy/compose.yml run --rm -T -v /srv/acloud-backups:/backups acloud backup:create /backups/$(date +\%Y-\%m-\%d-\%H\%M) >> /var/log/acloud-backup.log 2>&1
```

The command refuses a directory that already holds a backup, so every run needs a new name; delete old directories yourself. Copy them off the machine (rsync, restic, rclone). If you also copy the data volume itself, leave out `ready-apps`: the server makes that folder anew.

To restore on a new machine: set up the new instance (`deploy/setup.sh`, put the old `APP_KEY` into `deploy/.env`), start only the database, and run the restore before the first start of the server. The target must have no users and no files.

```sh
docker compose -f deploy/compose.yml up -d db
docker compose -f deploy/compose.yml run --rm -v /srv/acloud-backups:/backups:ro acloud \
  backup:restore /backups/2026-12-16-0215
docker compose -f deploy/compose.yml up -d
```

## Traefik

`deploy/compose.traefik.yml` puts a.cloud behind an existing Traefik v3. Set these in `deploy/.env`:

| Variable | Default | Meaning |
| --- | --- | --- |
| `ACLOUD_HOST` | from `APP_URL` | host name the router matches |
| `ACLOUD_EDGE_NETWORK` | `acloud-edge` | network created for the link between Traefik and a.cloud |
| `ACLOUD_EDGE_SUBNET` | `172.31.250.0/24` | its fixed subnet, the only place `X-Forwarded-For` is believed |
| `TRAEFIK_ENTRYPOINT` | `websecure` | entry point name |
| `TRAEFIK_CERTRESOLVER` | `letsencrypt` | certificate resolver name |

```sh
docker compose -f deploy/compose.yml -f deploy/compose.traefik.yml up -d
```

a.cloud believes the client address in `X-Forwarded-For` only when the connection comes from `TRUSTED_PROXIES`, and every per-address limit (login throttle, transfer caps) depends on it. `compose.yml` therefore trusts nobody. The Traefik override creates a dedicated network `acloud-edge` with a fixed subnet, attaches a.cloud to it and nothing else, and trusts exactly that subnet. Your Traefik must join this network and nobody else may, otherwise that container could forge addresses. With Traefik in Docker Compose:

```yaml
services:
  traefik:
    networks: [default, acloud-edge]
networks:
  acloud-edge:
    external: true
```

or once by hand: `docker network connect acloud-edge <traefik container>`. If the subnet collides with one of yours, change `ACLOUD_EDGE_SUBNET`. Without Traefik in Docker (a proxy on the host or another machine), set `TRUSTED_PROXIES` yourself to that proxy's address, never to a whole private range.

The override stops publishing the port, speaks HTTP/1.1 to the backend (set `ACLOUD_BACKEND_SCHEME=h2c` in `deploy/.env` for HTTP/2 cleartext, which measured slower for large bodies, see Throughput), adds security headers, health-checks `/status.php`, and sets no request body limit, so there is no buffering middleware in the way of large uploads.

Traefik's read and write timeouts are an entry point setting and cannot be set from labels. Large uploads and downloads need them raised in Traefik's static configuration, or the proxy cuts long transfers:

```yaml
entryPoints:
  websecure:
    transport:
      respondingTimeouts:
        readTimeout: 0s
        writeTimeout: 0s
        idleTimeout: 180s
```

`0s` means no timeout.

To try the whole thing locally with its own Traefik and a self-signed certificate (a demo, not for production: the self-signed certificate, and Traefik reads container labels through a read-only Docker API proxy that still sees every container on the host):

```sh
docker compose -p acloud-demo --env-file deploy/.env --env-file deploy/demo.env \
  -f deploy/compose.yml -f deploy/compose.traefik.yml -f deploy/compose.demo.yml up -d
```

Then open `https://acloud.localhost:8443` and accept the certificate warning.

Base images are pinned by digest in `deploy/Dockerfile`, `compose.yml` and `compose.demo.yml`, so a rebuild never silently picks up a different image. To update one, look up the new digest of the tag (`docker buildx imagetools inspect <image:tag>`) and replace it together with the tag.

## Connecting Nextcloud clients

1. Install the Nextcloud desktop or mobile app.
2. Enter your `APP_URL` as the server address (for a first look: `http://localhost:8080`; the mobile apps warn about plain http, see Traefik above for https).
3. The app opens a browser page (login flow v2). Sign in there and press the approve button.
4. The app receives an app password and starts syncing. You can revoke it later under Account, Connected apps.

Without a browser flow, create an app password on that page and use it with your user name in any WebDAV client at `/remote.php/dav/files/<user>/`. With two-factor authentication turned on, only app passwords work for WebDAV and the client protocol.

## Single sign-on with Keycloak

Single sign-on uses OpenID Connect with PKCE, state and a fully validated ID token. In the administration under Single sign-on you add providers; several can exist at once.

1. In Keycloak create a client (client type OpenID Connect, client authentication on, standard flow on). Valid redirect URI: `<APP_URL>/auth/sso/<slug>/callback`, where `<slug>` is the short name you give the provider here, for example `keycloak`. Back-channel logout URL: `<APP_URL>/auth/sso/<slug>/backchannel-logout`.
2. In a.cloud open Administration, Single sign-on, add a provider: the slug, a label for the button, the issuer (`https://keycloak.example.com/realms/<realm>`), the client ID and the client secret.
3. Choose how people arrive: create accounts on first sign-in, link by verified email, restrict by email domain or group. The mapping fields name the claims for user name, display name, email, quota, groups and the administrator role.
4. The login page now shows a button per provider. "Single sign-on only" turns password sign-in off for everybody except an administrator who still has a password (the emergency administrator).

The server refuses issuers on private or insecure addresses, so a Keycloak on `localhost` or `http` is rejected. For a test setup on one machine set `OIDC_ALLOW_PRIVATE_NETWORKS=true` in `deploy/.env`; do not set it in production. `server/tests/keycloak/` holds a Keycloak with a ready realm that the automated tests use.

## Previews of PDF and text files

Thumbnails of PDF, text and Markdown files are made by a separate process, `acloud-render`, that gets the file on its standard input, has CPU, memory and core-dump limits, and a 15 second timeout. On Linux it also drops all file system access, TCP and UDP network access and signals to other processes with Landlock (the newest ABI the kernel knows, best effort) before it reads a byte. The same holds for the text extractor, `acloud-extract`. Landlock needs kernel 5.13 or newer built with `CONFIG_SECURITY_LANDLOCK` and `landlock` in the active security modules (`lsm=` on the kernel command line, or the default list of your distribution). On a kernel without it the child processes refuse to run, so previews and text extraction fail, unless you set `ACLOUD_ALLOW_UNCONFINED=1` (in `deploy/.env`, passed on by `compose.yml`); the server then logs a warning once per start that the child runs with CPU and memory limits only. Docker Desktop's virtual machine has no Landlock, Ubuntu 24.04 has. The Linux test that proves the confinement fails instead of skipping when the environment variable `CI` is set.

## Throughput

One 512 MB file, one WebDAV `PUT` and one `GET` with curl, three runs each. Every number below was measured on 2026-12-16 with a build of the profile that was then called `quick` (thin LTO, 16 codegen units): the native process is that build, the Docker rows ran in the image `acloud:local` built from it. These are the same settings the release profile has now, but no number below was measured with the current release image. Both sets ran on the same Apple silicon laptop while other work was running on it.

| Where | Protocol | Upload MB/s | Download MB/s |
| --- | --- | --- | --- |
| Native process, no Docker | HTTP/1.1 | 221 to 395 | 713 to 2923 (page cache) |
| Native process, no Docker | h2c | 161 to 285 | 466 to 607 |
| Docker Desktop, published port | HTTP/1.1 | 64 to 86 | 89 to 117 |
| Docker Desktop, published port | h2c | 46 to 55 | 1 to 48 (the run ended when Docker Desktop restarted) |
| Docker Desktop, plain nginx serving the same file | HTTP/1.1 | | 94 to 131 |

Reading the table: inside Docker Desktop the published port is the limit, since nginx serving a static file through it is no faster than a.cloud. On Linux or natively a.cloud is limited by the disk. HTTP/1.1 was faster than h2c for large bodies in both settings, which is why Traefik talks HTTP/1.1 to the backend by default. Traefik itself was not measured. `cargo xtask bench <url> --user <name> --password <app password>` repeats the upload and download measurement over HTTP/1.1.

Memory under stalled clients, measured the same day with a release build: 600 stalled downloads held 195 MB over idle and 600 stalled uploads 35 MB. That relies on read buffers being allocated on the async workers and upload buffers not being allocated before the first full chunk arrives; allocating them on blocking threads held several times as much.

## Benchmarks

`bench/run.sh` compares a.cloud with the official `nextcloud:35.0.4-apache` and `nextcloud:35.0.4-fpm` images (`NEXTCLOUD_VERSION` changes the version), each with PostgreSQL and Redis, tuned as Nextcloud recommends (opcache, APCu, Redis locking, an app password). All app containers get the same CPU and memory limits and the same data, and `oha` runs in a container. It prints a markdown table with p50, p99 and throughput together with the machine and the image versions. A table is only worth something from a quiet machine; there are no published numbers.

## Development

Requires the Rust toolchain from `rust-version` in `Cargo.toml`, PostgreSQL, Node 24 and pnpm.

```sh
export DATABASE_URL=postgres://acloud@127.0.0.1:5499/acloud
cargo xtask verify            # every rule of AGENTS.md as a check, with file:line and the fix
cargo xtask verify --only react
cargo xtask ci --linux        # every merge check, locally, Rust checks on Linux in Docker (docs/ci.md)
cargo xtask ci-db status      # the private PostgreSQL the checks use
cargo xtask smoke http://127.0.0.1:8080 --user NAME --password APP_PASSWORD_OR_PASSWORD
cargo xtask nextcloud-drift   # recorded upstream files that changed since the pinned commit
```

Tests run against a real PostgreSQL from `DATABASE_URL`. `AGENTS.md` describes the layout and the rules; the rules are enforced by `xtask`, not by prose. GitHub Actions is switched off for the organisation, so GitHub runs no checks: run `cargo xtask ci` before every merge and keep `target/ci/report.json` as evidence (`docs/ci.md`). `cargo xtask nextcloud-drift` is no longer run on a schedule; run it by hand.
