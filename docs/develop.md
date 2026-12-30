# Working on a.cloud

The rules are in [`AGENTS.md`](../AGENTS.md), for people and agents alike. `cargo xtask verify` checks them. How to send a change is in [`CONTRIBUTING.md`](../CONTRIBUTING.md).

## Commands

The tools and their versions are in [checks before a merge](ci.md#tools). A test run starts a PostgreSQL of its own unless `DATABASE_URL` names one.

```sh
cargo xtask verify
cargo xtask verify --only size
cargo xtask ci --changed origin/main --title "fix(files): keep the name after a move"
cargo xtask smoke http://127.0.0.1:8080 --user NAME --password APP_PASSWORD_OR_PASSWORD
cargo xtask nextcloud-drift
```

| Command | Does |
| --- | --- |
| `verify` | every rule as a check, with file, line and the cure |
| `ci` | everything a merge needs, see [checks before a merge](ci.md) |
| `smoke` | signs in to a running server, uploads, downloads, shares and connects a client the way the Nextcloud app does |
| `nextcloud-drift` | lists recorded files of Nextcloud that changed since the pinned commit. Run it by hand |

## Build the images yourself

`deploy/compose.build.yml` adds the source builds and names the results `acloud:local` and `acloud-db:local`:

```sh
docker compose -f deploy/compose.yml -f deploy/compose.build.yml up -d --build
```

The server build needs about 2 GB of free memory per compiler job (`ACLOUD_BUILD_JOBS`, 4 by default). [Packages](https://github.com/orgs/a-cloud-dev/packages) shows which published versions exist.

Base images are pinned by digest in `deploy/Dockerfile`, `deploy/Dockerfile.db` and `deploy/compose.demo.yml`, so a build never silently picks up a different image. To update one, look up the new digest of the tag (`docker buildx imagetools inspect <image:tag>`) and replace it together with the tag.

## Measure

- `cargo xtask bench <url> --user <name> --password <app password>` uploads and downloads one large file over HTTP/1.1.
- `cargo xtask search-bench --chunks 100000` measures the search against `docs/quality-targets.toml`.
- `bench/run.sh` puts a.cloud beside the official Nextcloud images, with the same limits and data, and prints a table with the machine and the versions. A table is only worth something from a quiet machine. There are no published numbers.

## Licences of foreign software

`THIRD-PARTY-LICENCES.txt` holds the licence texts of all foreign software in the images and goes into each of them. The page "About a.cloud" links to it, and shows a signed-in person the texts packed with each app they may open. After a change of a lock file run `cargo xtask licences` and commit the file; `cargo xtask verify` says when it no longer fits. What no lock file knows stands in `vendor/acloud-licences/data/list.toml`, a copy of the same crate in the SDK.

The embed image is not published, the reason stands in that list at `held`. Built at home, it links the ONNX Runtime itself.

Open questions about two parts:

- `hayro-font` 0.6.0 reads fonts in PDF files. Its package says MIT OR Apache-2.0 and does not say where its tables come from. `glyph_names.rs` has all 4281 names of the Adobe Glyph List (BSD-3-Clause, the text is in the file) and 127 more, `tex_glyph_names.rs` has 282 names, `metrics.rs` has the widths of the 14 standard fonts. The origin of the 127, the 282 and the widths is not known.
- The database image stands on the PostgreSQL image on Alpine Linux, see [database image](database-image.md).
