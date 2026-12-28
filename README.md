<p align="center">
  <img src="docs/images/files.webp" alt="The files of a.cloud in the browser: folders and documents in a list, with a filter by name" width="960">
</p>

<p align="center">
  <strong>Your files and your team on your own server.</strong><br>
  Open-source files, search and apps from a store. Built with Rust and PostgreSQL.
</p>

<p align="center">
  <a href="docs/install.md"><strong>Install, update, save and restore</strong></a> &nbsp; · &nbsp;
  <a href="docs/README.md">All documents</a> &nbsp; · &nbsp;
  <a href="docs/releases">Release notes</a> &nbsp; · &nbsp;
  <a href="docs/feature-map.toml">Feature map</a> &nbsp; · &nbsp;
  <a href="LICENSE">AGPL-3.0</a>
</p>

**Keep your existing clients.** Connect [Nextcloud sync apps](#connecting-nextcloud-clients) for files or mount them over WebDAV. AI agents connect through MCP at `/mcp`, with a token a person makes under Account, Agents.

**Apps as plugins.** a.cloud itself is files, sharing, search, accounts and administration. Calendar, contacts, mail, chat, wiki, projects and editors for documents are not part of it. Apps are installed from the store in the administration.

> [!NOTE]
> a.cloud is pre-1.0. Try sample files and test your backups before moving a team. Read the known limits in the [notes for 0.7](docs/releases/0.7.md) first.

## Quick start

On a Linux machine with Git and Docker with Compose 2.24.4 or newer:

<!-- x-release-please-start-version -->

```sh
git clone --depth 1 --branch v0.7.2 https://github.com/a-cloud-dev/a.cloud.git
cd a.cloud
deploy/setup.sh http://localhost:8080
docker compose -f deploy/compose.yml up -d
```

<!-- x-release-please-end -->

Open http://localhost:8080 on the same machine. The first page creates the first administrator.

[Installing, updating, saving and restoring](docs/install.md) has the rest: the installation behind Traefik with https, all settings, backups and the way back.

<details>
<summary><strong>How the containers are set up, a check from outside, and replicas</strong></summary>

The server listens on port 8080 inside the container and is published on `127.0.0.1` only. The database is never published; it lives on an internal network. The root filesystem is read-only, all capabilities are dropped, and the server runs as a user without rights.

To check the installation from the outside: `cargo xtask smoke http://localhost:8080` (needs a Rust toolchain) signs in, uploads, downloads, shares and connects a client the way the Nextcloud app does.

Sessions and the cache live in PostgreSQL, so several replicas can share one database. Replicas also need the same `/data` and the same `APP_KEY`:

```sh
docker compose -f deploy/compose.yml -f deploy/compose.traefik.yml up -d --scale acloud=3
```

With the default named volume that works on one host. Across hosts, mount a shared file system at `/data`. Three replicas need more database connections than the 100 of `compose.yml`: `docs/services.md` has the numbers.

To try the installation behind Traefik on one machine, with a Traefik of its own and a self-signed certificate (not for production):

```sh
docker compose -p acloud-demo --env-file deploy/.env --env-file deploy/demo.env \
  -f deploy/compose.yml -f deploy/compose.traefik.yml -f deploy/compose.demo.yml up -d
```

Then open `https://acloud.localhost:8443` and accept the certificate warning.

The Traefik file speaks HTTP/1.1 to a.cloud. `ACLOUD_BACKEND_SCHEME=h2c` in `deploy/.env` switches to HTTP/2 without encryption, which measured slower for large files, see Throughput. It sets no limit for the size of a request.

Base images are pinned by digest in `deploy/Dockerfile`, `deploy/Dockerfile.db` and `deploy/compose.demo.yml`, so a build never silently picks up a different image. To update one, look up the new digest of the tag (`docker buildx imagetools inspect <image:tag>`) and replace it together with the tag.

</details>

### Building the images yourself

Only for development. `deploy/compose.build.yml` adds the source builds and names the results `acloud:local` and `acloud-db:local`:

```sh
docker compose -f deploy/compose.yml -f deploy/compose.build.yml up -d --build
```

The server build needs about 2 GB of free memory per compiler job (`ACLOUD_BUILD_JOBS`, 4 by default). The images of a release come from `.github/workflows/release.yml`, which runs only while GitHub Actions is switched on (see `docs/ci.md`). [Packages](https://github.com/orgs/a-cloud-dev/packages) shows which versions exist.

### Licences

a.cloud is AGPL-3.0-or-later, see `LICENSE` and `NOTICE`. `THIRD-PARTY-LICENCES.txt` holds the licence texts of all foreign software in the images and goes into each of them; the page "About a.cloud" links to it. After a change of a lock file run `cargo xtask licences` and commit the file, `cargo xtask verify` says when it no longer fits. What no lock file knows stands in `vendor/acloud-licences/data/list.toml`, a copy of the same crate in the SDK.

A signed-in person also finds there the texts packed with each app they may open.

The embed image is not published yet, the reason stands there at `held`. Built at home, it links the ONNX Runtime itself.

Known about two parts:

- `hayro-font` 0.6.0 reads fonts in PDF files. Its package says MIT OR Apache-2.0 and does not say where its tables come from. `glyph_names.rs` has all 4281 names of the Adobe Glyph List (BSD-3-Clause, the text is in the file) and 127 more, `tex_glyph_names.rs` has 282 names, `metrics.rs` has the widths of the 14 standard fonts. The origin of the 127, the 282 and the widths is not known.
- The database image stands on the PostgreSQL image on Alpine Linux, see `docs/database-image.md`.

### Sending mail

The server sends no mail on its own. Under Administration → Outgoing mail an administrator enters an existing mail server, for example Amazon SES, Brevo or the one of the organisation. Apps send invitations and messages through it.

## Connecting Nextcloud clients

1. Install the Nextcloud desktop or mobile app.
2. Enter your `APP_URL` as the server address (for a first look: `http://localhost:8080`; the mobile apps warn about plain http, see [behind Traefik](docs/install.md#behind-traefik-for-others-to-use) for https).
3. The app opens a browser page (login flow v2). Sign in there and press the approve button.
4. The app receives an app password and starts syncing. You can revoke it later under Account, Connected apps.

Without a browser flow, create an app password on that page and use it with your user name in any WebDAV client at `/remote.php/dav/files/<user>/`. With two-factor authentication or single sign-on only, only app passwords work for WebDAV and the client protocol; administrators without a second factor keep their password under single sign-on only.

## Single sign-on with Keycloak

Single sign-on uses OpenID Connect with PKCE, state and a fully validated ID token. In the administration under Security you add providers; several can exist at once.

1. In Keycloak create a client (client type OpenID Connect, client authentication on, standard flow on). Valid redirect URI: `<APP_URL>/auth/sso/<slug>/callback`, where `<slug>` is the short name you give the provider here, for example `keycloak`. Back-channel logout URL: `<APP_URL>/auth/sso/<slug>/backchannel-logout`.
2. In a.cloud open Administration, Security, and add a provider: the slug, a label for the button, the issuer (`https://keycloak.example.com/realms/<realm>`), the client ID and the client secret.
3. Choose how people arrive: create accounts on first sign-in, link by verified email, restrict by email domain or group. The mapping fields name the claims for user name, display name, email, quota, groups and the administrator role.
4. The login page now shows a button per provider. "Single sign-on only" turns password sign-in off for everybody except an administrator who still has a password (the emergency administrator). App passwords made before keep working. The identity provider cannot end them: disable the person in a.cloud to end them, or reset their password.

The server refuses issuers on private or insecure addresses, so a Keycloak on `localhost` or `http` is rejected. For a test setup on one machine set `OIDC_ALLOW_PRIVATE_NETWORKS=true` in `deploy/.env`; do not set it in production. `server/tests/keycloak/` holds a Keycloak with a ready realm that the automated tests use.

## Previews of PDF and text files

Thumbnails of PDF, text and Markdown files are made by a separate process, `acloud-render`, that gets the file on its standard input, has CPU, memory and core-dump limits, and a 15 second timeout. The same holds for the text extractor, `acloud-extract`, and for `acloud-compile`, which prepares apps.

On Linux the child also shuts itself in before it reads a byte: it sets its limit of open files to zero, so that on every kernel it can open neither a socket nor a file any more, and it applies the newest rules of Landlock the kernel knows. What a child that was taken over through a harmful file could still do depends on the kernel:

| Kernel | For example | A child that was taken over could still |
| --- | --- | --- |
| 6.12 or newer, recommended | Debian 13 | change permissions and dates of files of the server |
| 6.2 to 6.11 | Ubuntu 24.04 with its first kernel | also send signals to the server and so end it |
| 5.13 to 6.1 | Debian 12, Ubuntu 22.04 | also empty files of the server, without reading them |
| older, or without Landlock | Docker Desktop | the child refuses to run |

The server says in its log at the start and on the page System health which protection its kernel lacks. Landlock needs `CONFIG_SECURITY_LANDLOCK` and `landlock` in the active security modules (`lsm=` on the kernel command line, or the default list of your distribution). Without it there are no previews and no search inside PDF and Office files, unless you set `ACLOUD_ALLOW_UNCONFINED=1` (in `deploy/.env`, passed on by `compose.yml`). The child then still opens no socket and no file, but if it is taken over it can delete, rename and empty every file of the server, end the server, and where the system lets processes of one user look into each other, read its memory with all keys. Use it only where nobody uploads files you do not trust. With Landlock in the kernel the setting changes nothing. The Linux test that proves the confinement fails instead of skipping when the environment variable `CI` is set.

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

Tests run against a real PostgreSQL from `DATABASE_URL`. `AGENTS.md` describes the layout and the rules; the rules are enforced by `xtask`, not by prose. GitHub Actions is switched off for the organisation, so GitHub runs no checks: run `cargo xtask ci` before every merge and keep `target/ci/report.json` as evidence (`docs/ci.md`). Run `cargo xtask nextcloud-drift` by hand.
