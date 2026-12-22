# Checks before a merge

GitHub Actions is switched off for the whole organisation (no budget). GitHub runs no check, and a pull request without a red mark proves nothing. Every check runs locally; the evidence for a merge is `target/ci/report.json` of a run on the commit to be merged.

```sh
cargo xtask ci --changed origin/main --title "fix(ci): run checks locally"
```

`report.json` holds the commit, a dirty flag (uncommitted changes, or a commit that moved during the run), the tool versions and every step with its result, duration and log. A merge needs `passed: true`, `dirty: false`, the merged commit and a title. Each step writes its output to `target/ci/<step>.log`.

## Results

| Result | Meaning |
| --- | --- |
| `ok` | ran and succeeded |
| `FAIL` | ran and failed, or a required tool is missing; the log and summary name the install command |
| `BLOCKED` | a step it needs did not succeed |
| `NOT COVERED` | did not run here; never counts as passed |

`FAIL` and `BLOCKED` fail the run.

## Options

| Option | Effect |
| --- | --- |
| `--changed <ref>` | select checks from the diff since the merge base with `<ref>`, including uncommitted and untracked files |
| `--title <title>` | check the pull request title against Conventional Commits; without it the check is NOT COVERED |
| `--linux` | the Rust checks run in a Linux container, see below |
| `--jobs <n>` | steps that run at once, 3 by default; steps sharing a Cargo target directory never overlap |
| `--skip-wasm-size` | leave the wasm size budget out (NOT COVERED) |
| `--skip-engines`, `--only-engines`, `--only-editor` | the split used by the workflows |

`CARGO_BUILD_JOBS` is 5 and `CARGO_INCREMENTAL` 0 unless set otherwise. Leave at least 25 GB of disk free.

## What is selected

Without `--changed` everything runs. With it, `.github/scripts/ci-paths.py` chooses:

- **Public Pages:** changes inside `site/` run a Chromium test at the deployed `/a.cloud/` path.
- **Documentation:** ordinary Markdown runs only the policy checks.
- **App:** app source and test changes run the plugin CLI checks, backend tests, the web checks and build, verification and the dependency audit. Browser editor code also triggers the real WASM checks.
- **Engines and editor:** changes to standalone engine probes run the engine checks. Changes to the production editor also run the app, editor, engine and real WASM checks.
- **Shared and unknown:** lockfiles, dependency manifests, shared libraries, Docker input, workflows and verification tools run everything. Changes in several areas run the union.

Everything also runs when the base is not a commit, the classifier differs from the one at the base, or its answer is incomplete. The classifier's own test (`python3 .github/scripts/test-ci-paths.py`) is part of every run.

The `component clippy` and `component test` steps (`-p acloud --features component-runtime`) exist only while `server/Cargo.toml` declares that feature, and need the wasm target.

## Tools

| Tool | Version | Install |
| --- | --- | --- |
| Rust | `rust-version` in `Cargo.toml` | `rustup` |
| wasm target | | `rustup target add wasm32-unknown-unknown` |
| cargo-deny | 0.22.3 | `cargo install --locked --version 0.22.3 --root <state>/tools cargo-deny` |
| wasm-bindgen | 0.2.130 | `cargo install --locked --version 0.2.130 --root <state>/tools wasm-bindgen-cli` |
| wasm-opt | binaryen version_133 | see below |
| Node, pnpm | 24 or newer, 10.6.3 | `brew install node`, `npm install --global pnpm@10.6.3` |
| Python | 3.11 or newer | `brew install python` |
| Chromium | the one of the locked Playwright | `pnpm --dir server exec playwright install chromium` |
| PostgreSQL | 17 | `brew install postgresql@17` |

`<state>` is `.claude/worktrees/.local-ci` in the main checkout, shared by all git worktrees; `ACLOUD_CI_HOME` overrides it. `<state>/tools/bin` is searched first.

binaryen for Apple silicon is `binaryen-version_133-arm64-macos.tar.gz` from the `version_133` release of WebAssembly/binaryen, 7810532 bytes, sha256 `ad66da82ac13f163e424b1643f16c6dfcccc98b5966296b43e52d3cab04f84a8`. Unpack it into `<state>/binaryen` and link `wasm-opt` into `<state>/tools/bin`; the failed step prints the full command with the checksum check.

## Database

With `DATABASE_URL` unset, a run that needs PostgreSQL starts a private server itself and leaves it running.

```sh
cargo xtask ci-db start
cargo xtask ci-db status
cargo xtask ci-db stop
```

It listens on `127.0.0.1:5499` (user and database `acloud`, trust authentication), keeps its data in `<state>/pg` and is started with `LC_ALL=C`, without which macOS aborts the postmaster. It only ever controls that data directory: if another server holds the port, it is left alone and `start` fails. All worktrees share it, so stop it only when no run is using it.

## Linux checks in Docker

```sh
cargo xtask ci --linux --changed origin/main --title "fix(ci): run checks locally"
```

With `--linux` the Rust checks (deny, plugin CLI, format, clippy, tests, verify, and the editor and engine workspaces) run in a Linux container instead of natively, never both. Web, glue and wasm checks stay on the host. Use it on macOS for merge evidence. Their results appear as `linux: <step>`, their logs under `target/ci/linux/`.

The Docker engine is the one the `docker` command talks to; choose another with the `DOCKER_HOST` environment variable. The sandbox tests are only covered when its kernel has Landlock, which Docker Desktop's does not. On macOS use a Colima VM of its own, with no host directory mounted:

```sh
colima start --profile acloud-ci --activate=false --vm-type vz --cpus 8 --memory 8 --disk 80 --mount none
DOCKER_HOST="unix://$HOME/.colima/acloud-ci/docker.sock" cargo xtask ci --linux
```

- The Docker client runs with an empty configuration written to `target/ci/docker-config`: no registry login or credential helper of yours is read. All images are public. (A credential helper of a stopped Docker Desktop otherwise makes every pull hang.)
- The server tests are one program, `server/tests/suite.rs`, because every program links the whole server again: 78 programs took 33 GB. A new test file is added there with `mod <name>;`. Only tests that change the state of the whole process or measure it stand alone in `server/Cargo.toml`. The check `test-programs` reports a file that no program contains.
- On aarch64 the image links with `lld`, as Rust does by default on x86_64. The GNU linker needs about 3 GB per test binary and was killed inside the 6 GB limit.
- `deploy/Dockerfile.ci` is the image `acloud-ci:local`, built on every run from the Docker cache. PostgreSQL 17 runs beside it on the private network `acloud-ci-net` and demands a password (`scram-sha-256`), made new for each run and handed over through the environment only. Test databases run with `fsync` and `jit` off: their content is thrown away, and the production image has `jit` off too. A test that opens another database takes the credentials from `DATABASE_URL`.
- The source is a `git archive` of the commit, sent to the container on standard input. With a dirty tree it is a snapshot of tracked and untracked files without ignored ones; `container_source` in the report names it, and `dirty` is true.
- The source, build output and Cargo registry are in volumes named `acloud-ci-*` and are reused: only changed files get a new time stamp, so Cargo rebuilds only what changed. Removing the volumes only costs a rebuild. Two runs cannot use them at once.
- The container runs as an ordinary user with 6 CPUs, 6 GB, no capabilities, no host path, no Docker socket and no published port. The run removes its own containers and database volume and nothing else.

To run one command in the same container, for example a failed suite:

```sh
cargo xtask ci-linux sh -c 'python3 scripts/suite_plugins.py --test-fixtures && cargo test -p acloud --test suite office::'
```

## Landlock

The sandboxed children (converter, extractor, renderer, editor) refuse to run without Landlock. `cargo xtask ci` asks the kernel for its Landlock ABI at run time:

- **Present** (a usual Linux host): no switch is set, the confinement tests run, confinement counts as covered.
- **Missing** (macOS, Docker Desktop): the server test steps (`test`, `component test`) get `ACLOUD_ALLOW_UNCONFINED=1`, the confinement tests are skipped by name, and `landlock confinement` is NOT COVERED. A green run then says nothing about confinement. An inherited `ACLOUD_ALLOW_UNCONFINED` is always removed. The product default is unchanged.

The report field `landlock` is that of the host; the `linux: landlock confinement` entry is that of the container.

## Not covered

| Check | Where | Reason |
| --- | --- | --- |
| Landlock confinement | native macOS, Docker Desktop | no Landlock in either kernel; covered by `--linux` on a kernel with Landlock |
| Live TeX compilation (`tex-compiler.yml`) | native macOS, kernels without Landlock | needs Landlock; covered by `--linux` on a kernel that has it, the image carries TeX Live |
| Large stall test | native macOS, Docker Desktop | it exhausts the network buffers. Never run it there, also not with `--ignored` |
| `acloud-mail` imap `strict::im_01_floods_do_not_grow_the_process_memory` | native macOS | reads `/proc/self/statm`; runs with `--linux` |
| `acloud-mail` smtp `smtp_auth::au_05_failures_from_one_address_do_not_lock_the_account_for_another` | native macOS | binds `127.0.0.2`; runs with `--linux` |
| Code behind `cfg(target_os = "linux")` | native macOS | neither linted nor tested; covered with `--linux` |

Keycloak tests stay `ignored`, as before.

## Workflows without a local replacement

`image.yml`, `db-image.yml`, `release.yml`, `pages.yml` (deployment; its catalog check runs locally) and `nextcloud-drift.yml` publish or schedule. They do not run while Actions is off. `cargo xtask nextcloud-drift` can be run by hand.

## Reactivating GitHub Actions

The workflow files are unchanged and kept. For each repository:

```sh
gh api -X PUT repos/a-cloud-dev/<repo>/actions/permissions -F enabled=true -f allowed_actions=all
gh workflow list --all --repo a-cloud-dev/<repo>
gh workflow enable <workflow> --repo a-cloud-dev/<repo>
```

Run `gh workflow enable` once per workflow that should run again. Then update this document and `README.md`.
