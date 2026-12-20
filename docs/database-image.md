# Database image

`ghcr.io/henryschwerdt/a.cloud-db` is PostgreSQL 17 (Alpine) with pgvector 0.8.1, built from `deploy/Dockerfile.db` by `.github/workflows/db-image.yml` for amd64 and arm64. The workflow starts the image with 1 GB, checks the tuning and the `vector` extension, and publishes `latest` and `17-pgvector0.8.1` from main and the version from a `v*` tag.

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

With PostgreSQL as the event bus, each app process can open up to four event-listener connections in addition to its `DB_MAX_CONNECTIONS` request pool. Include them when budgeting `PG_MAX_CONNECTIONS`. An event bus configured to use NATS does not open these PostgreSQL listener connections.
