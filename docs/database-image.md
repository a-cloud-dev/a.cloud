# Database image

`ghcr.io/a-cloud-dev/a.cloud-db` is PostgreSQL 17 (Alpine) with pgvector 0.8.1, built from `deploy/Dockerfile.db` by `.github/workflows/db-image.yml` for amd64 and arm64. The workflow starts the image with 1 GB, checks the tuning and the `vector` extension, and publishes `latest` and `17-pgvector0.8.1` from main and from a `v*` tag also the version; a preview such as `v0.8.0-rc.1` does not become `latest`. While GitHub Actions is switched off (`docs/ci.md`) the workflow does not run: nothing is checked or published, and `cargo xtask ci` does not replace it.

The image is built from the root of the repository (`docker build --file deploy/Dockerfile.db .`), because it carries `LICENSE`, `NOTICE` and `THIRD-PARTY-LICENCES.txt` in `/usr/local/share/licenses/a.cloud`, beside the licence of pgvector out of the archive it is built from.

Apart from pgvector and the start script, everything in it comes unchanged from the official PostgreSQL image on Alpine Linux. Alpine contains packages under the GPL, BusyBox (GPL-2.0-only) among them. `THIRD-PARTY-LICENCES.txt` does not list the packages of Alpine, and the image has no source code of them. `docker run --rm --entrypoint apk <image> list --installed` shows each package with its licence; the sources are kept by Alpine at <https://gitlab.alpinelinux.org/alpine/aports>.

At start `deploy/db-tune.sh` reads the container's memory limit (cgroup, else the host's memory) and starts PostgreSQL with:

| Setting | Default | Override |
| --- | --- | --- |
| `max_connections` | 100 | `PG_MAX_CONNECTIONS` |
| `shared_buffers` | memory / 4, 32 MB to 16 GB | `PG_SHARED_BUFFERS` |
| `effective_cache_size` | memory × 3/4 | `PG_EFFECTIVE_CACHE_SIZE` |
| `maintenance_work_mem` | memory / 16, 32 MB to 2 GB | `PG_MAINTENANCE_WORK_MEM` |
| `work_mem` | (memory − shared buffers) / (3 × connections), 4 to 64 MB | `PG_WORK_MEM` |
| `random_page_cost` | 1.1 (SSD) | `PG_RANDOM_PAGE_COST` |
| `effective_io_concurrency` | 200 | `PG_EFFECTIVE_IO_CONCURRENCY` |
| `wal_compression`, `max_wal_size`, `checkpoint_completion_target` | on, 2GB, 0.9 | `PG_WAL_COMPRESSION`, `PG_MAX_WAL_SIZE`, `PG_CHECKPOINT_COMPLETION_TARGET` |
| `jit` | off | `PG_JIT` |
| `log_min_duration_statement` | 1000 ms | `PG_LOG_MIN_DURATION_STATEMENT` |

`PG_MEMORY_MB` replaces the measured memory. Any other setting goes after the command, as with the plain PostgreSQL image: `command: ["postgres", "-c", "log_statement=ddl"]`. In `deploy/compose.yml` the memory comes from `DB_MEMORY` (1g by default); raise it and the settings follow.

## Connections per app process

Each app process opens up to `DB_MAX_CONNECTIONS` connections for requests, plus one more that every event-bus subscriber of the process shares (`LISTEN`/`NOTIFY`, fan-out in the process). With NATS as the event bus, that extra connection does not exist. Set `PG_MAX_CONNECTIONS` to at least `processes * (DB_MAX_CONNECTIONS + 1)`, plus headroom for migrations, backups and `psql`.

Inside `DB_MAX_CONNECTIONS`, one other listener holds one connection for the life of the process: sign-in invalidation.
