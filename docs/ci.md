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
| `--only <step>,<step>` | run only these steps; what they need must already be built |
| `--shard <n>/<count>` | run one part of `test`, a browser suite or the app pages; together the parts run every test once |
| `--linux` | the Rust checks run in a Linux container, see below |
| `--jobs <n>` | steps that run at once, 3 by default; steps sharing a Cargo target directory never overlap |

`CARGO_BUILD_JOBS` is 5 and `CARGO_INCREMENTAL` 0 unless set otherwise. Leave at least 25 GB of disk free.

## What is selected

Without `--changed` everything runs. With it, `.github/scripts/ci-paths.py` chooses:

- **Public Pages:** Run `npm ci --prefix site/handbook` with Node 24 before the first build. Astro Starlight renders the documentation with Pagefind search from the validated pages in `target/handbook.json`. The command `cargo xtask site` writes the website to `target/site/a.cloud` from `site/`, `docs/`, the SDK and the apps at the commits in `site/sources.toml`. It fails for dead links, missing pictures and texts in no menu. A Chromium test then looks at it below the deployed `/a.cloud/` path.
- **Documentation:** ordinary Markdown runs only the policy checks.
- **App:** app source and test changes run backend tests, the web checks and build, verification and the dependency audit.
- **Shared and unknown:** lockfiles, dependency manifests, shared libraries, Docker input, workflows and verification tools run everything. Changes in several areas run the union.

Everything also runs when the base is not a commit, the classifier differs from the one at the base, or its answer is incomplete. The classifier's own test (`python3 .github/scripts/test-ci-paths.py`) is part of every run.

## Helper programs

Some tests of the server suite start `acloud-compile` and `acloud-render`. `cargo test --workspace`, as in the step `test`, builds both before the first test. `cargo test -p acloud` does not: a test that misses its helper fails at once and names the command that builds it. On macOS `acloud-render` refuses to work unless the tests run with `ACLOUD_ALLOW_UNCONFINED=1`; the test says so too.

## Browser suite

The steps `browser suite chromium`, `browser suite firefox` and `browser suite webkit` run `server/resources/e2e` against the server built by `browser server`. Every Playwright worker starts a server of its own with a new database `browser_suite_<port>` beside the one in `DATABASE_URL`, signs in once and reuses that session; both are removed at the end. A spec that needs a server without the traces of others names it with `test.use({ world: '…' })`. Server logs are in `server/test-results/servers`.

```sh
cargo build -p acloud -p acloud-render -p acloud-extract -p acloud-runtime
pnpm --dir server e2e
pnpm --dir server exec playwright test files --project=firefox
```

`pnpm e2e` builds the frontend, the gallery pages and the plugin of `server/tests/fixtures/page-probe` first; the last line uses what is built.

The plugin is built with a checkout of the SDK: `sdk` beside the main checkout, or the one `ACLOUD_SDK` names. `plugin-page.spec.ts` installs it from a registry of its own, `plugin-together.spec.ts` starts a second server on the same database for it. On macOS set `ACLOUD_ALLOW_UNCONFINED=1` when you start the suite by hand.

The steps `app pages chromium`, `app pages firefox` and `app pages webkit` run `server/resources/e2e-plugins` against the mock server. By hand:

```sh
pnpm --dir server exec playwright install webkit
pnpm --dir server build && pnpm --dir server build:plugins
pnpm --dir server exec playwright test -c playwright.plugins.config.ts surface --project=webkit
```

A browser test waits for what should happen, never for a fixed time. Time that has to pass runs on the clock of the page (`page.clock.install()` before the page loads, then `timePasses` of `server/resources/e2e/support/moments.ts`). The check `browser-waits` refuses a new `waitForTimeout`; its list names the two security tests that keep one.

Speed is measured by hand on a quiet machine and never decides about a release. In the browser that is every `*.measure.ts`, in Rust every test with `#[ignore = "a measurement"]`:

```sh
MEASURE=1 pnpm --dir server exec playwright test
MEASURE=1 pnpm --dir server exec playwright test -c playwright.plugins.config.ts --project=chromium
cargo test -p acloud-core --test it -- --ignored --nocapture the_start_page_reads
```

Without a download, a WebKit that is already in the browser cache (`~/Library/Caches/ms-playwright` on macOS) can be close enough: put `launchOptions: { executablePath: '<cache>/webkit-<revision>/pw_run.sh' }` into the `use` of that project and do not commit it. The revision Playwright expects is in `browsers.json` of `playwright-core`. Playwright 1.66.1 expects 2413 and ran the surface specs with 2405. For the real server add a project `webkit` with the same `use` to a copy of `playwright.config.ts`.

## Tools

| Tool | Version | Install |
| --- | --- | --- |
| Rust | `rust-version` in `Cargo.toml` | `rustup` |
| wasm target | | `rustup target add wasm32-unknown-unknown` |
| cargo-deny | 0.22.3 | `cargo install --locked --version 0.22.3 --root <state>/tools cargo-deny` |
| Node, pnpm | 24 or newer, 10.6.3 | `brew install node`, `npm install --global pnpm@10.6.3` |
| Python | 3.11 or newer | `brew install python` |
| Chromium, Firefox, WebKit | the ones of the locked Playwright | `pnpm --dir server exec playwright install chromium firefox webkit` |
| PostgreSQL | 17 | `brew install postgresql@17` |
| pgvector | 0.8 or newer | `brew install pgvector` |

`<state>` is `.claude/worktrees/.local-ci` in the main checkout, shared by all git worktrees; `ACLOUD_CI_HOME` overrides it. `<state>/tools/bin` is searched first.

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

With `--linux` the Rust checks (deny, format, clippy, tests and verify) run in a Linux container instead of natively, never both. Web checks stay on the host. Use it on macOS for merge evidence. Their results appear as `linux: <step>`, their logs under `target/ci/linux/`.

The Docker engine is the one the `docker` command talks to; choose another with the `DOCKER_HOST` environment variable. The sandbox tests are only covered when its kernel has Landlock, which Docker Desktop's does not. On macOS use a Colima VM of its own, with no host directory mounted:

```sh
colima start --profile acloud-ci --activate=false --vm-type vz --cpus 8 --memory 8 --disk 80 --mount none
DOCKER_HOST="unix://$HOME/.colima/acloud-ci/docker.sock" cargo xtask ci --linux
```

- The Docker client runs with an empty configuration written to `target/ci/docker-config`: no registry login or credential helper of yours is read. All images are public. (A credential helper of a stopped Docker Desktop otherwise makes every pull hang.)
- The server tests are one program, `server/tests/suite.rs`, because every program links the whole server again: 78 programs took 33 GB. A new test file is added there with `mod <name>;`. Only tests that change the state of the whole process or measure it stand alone in `server/Cargo.toml`. The check `test-programs` reports a file that no program contains.
- On aarch64 the image links with `lld`, as Rust does by default on x86_64. The GNU linker needs about 3 GB per test binary and was killed inside the 6 GB limit.
- `deploy/Dockerfile.ci` is the image `acloud-ci:local`, built on every run from the Docker cache. The database is `acloud-ci-db:local`, built from `deploy/Dockerfile.db`, the published image with pgvector. It runs beside it on the private network `acloud-ci-net` and demands a password (`scram-sha-256`), made new for each run and handed over through the environment only. Test databases run with `fsync` and `jit` off: their content is thrown away, and the production image has `jit` off too. A test that opens another database takes the credentials from `DATABASE_URL`.
- The source is a `git archive` of the commit, sent to the container on standard input. With a dirty tree it is a snapshot of tracked and untracked files without ignored ones; `container_source` in the report names it, and `dirty` is true.
- The source, build output and Cargo registry are in volumes named `acloud-ci-*` and are reused: only changed files get a new time stamp, so Cargo rebuilds only what changed. Removing the volumes only costs a rebuild. Two runs cannot use them at once.
- The container runs as an ordinary user with 6 CPUs, 6 GB, no capabilities, no host path, no Docker socket and no published port. The run removes its own containers and database volume and nothing else.

To run one command in the same container, for example a failed suite:

```sh
cargo xtask ci-linux sh -c 'cargo test -p acloud --test suite files::'
```

## Landlock

The sandboxed children (extractor, renderer) refuse to run without Landlock. `cargo xtask ci` asks the kernel for its Landlock ABI at run time:

- **Present** (a usual Linux host): no switch is set, the confinement tests run, confinement counts as covered.
- **Missing** (macOS, Docker Desktop): the server test steps (`test`, `component test`) get `ACLOUD_ALLOW_UNCONFINED=1`, and `landlock confinement` is NOT COVERED. In Linux the confinement tests then fail, because a proof that did not run must not look green; use the Colima VM above. On macOS they do not exist, so a green native run says nothing about confinement. An inherited `ACLOUD_ALLOW_UNCONFINED` is always removed. The product default is unchanged.

The report field `landlock` is that of the host; the `linux: landlock confinement` entry is that of the container.

## What a check needs

A test that needs something the machine lacks may say NOT RUN by hand. With `CI` set, as `cargo xtask ci` and the container do, it fails: the tests of search by meaning without pgvector, the confinement tests without Landlock.

## Not covered

| Check | Where | Reason |
| --- | --- | --- |
| Landlock confinement | native macOS | no Landlock; covered by `--linux` on a kernel with Landlock, and red on one without |
| Large stall test | native macOS, Docker Desktop | it exhausts the network buffers. Never run it there, also not with `--ignored` |
| Code behind `cfg(target_os = "linux")` | native macOS | neither linted nor tested; covered with `--linux` |
| Greedy apps on a small server (`greedy_apps_at_once`) | everywhere | it needs a container with exactly 1 GiB. By hand: run the built `suite` of `acloud-runtime` with `docker run --memory 1g --memory-swap 1g` and `greedy_apps --ignored` |

Keycloak tests stay `ignored`, as before.

## Workflows without a local replacement

`tests.yml` runs the same steps as `cargo xtask ci`. `image.yml`, `db-image.yml`, `release.yml`, `pages.yml` (deployment; its catalog check runs locally) and `nextcloud-drift.yml` publish or schedule. They do not run while Actions is off. `cargo xtask nextcloud-drift` can be run by hand.

## Reactivating GitHub Actions

The workflow files are kept. For each repository:

```sh
gh api -X PUT repos/a-cloud-dev/<repo>/actions/permissions -F enabled=true -f allowed_actions=all
gh workflow list --all --repo a-cloud-dev/<repo>
gh workflow enable <workflow> --repo a-cloud-dev/<repo>
```

Run `gh workflow enable` once per workflow that should run again. Then update this document and `README.md`.

## A release

release-please keeps a pull request open with the next version and its changelog. After it is merged, `release.yml` finds that the version of `main` is not published yet and goes on in this order:

1. `tests.yml` runs every check of `cargo xtask ci` on that commit, in parallel jobs. Its jobs name the steps, and a test of `xtask` compares them with the list.
2. release-please makes the tag and a draft of the release.
3. The tag is put on the commit that was tested. release-please itself always tags the merge of its pull request, and a fix made after red tests would be missing.
4. The database image and the image are built from the tested commit, both are fetched without a login, and that version is installed once from nothing.
5. The draft becomes public, and the website is published.

`tests.yml` can also be started by hand, for any branch, before the release:

```sh
gh workflow run tests.yml --ref main
```

When something is red:

| Red | What stays behind | How it goes on |
| --- | --- | --- |
| The tests | Nothing: no tag, no draft, no image | Push the fix to `main`. The same version is tested and released with it. The fix is not in the changelog, which was written with the pull request |
| Anything, by chance | Whatever was made so far | Run the failed jobs again |
| Something after the draft, and the code needs a fix | The tag, a draft nobody else sees, perhaps images under the version and `latest` | Take the two steps below, then push the fix to `main` |

```sh
gh release delete v0.8.0 --cleanup-tag
gh pr edit <release pull request> --remove-label "autorelease: tagged" --add-label "autorelease: pending"
```

A tag is only moved while the release is a draft made by the same run. A published release keeps its tag.

A red job keeps its logs, traces and pictures as an artifact called `red-<job>-<number>`. The sandbox needs a runner with Landlock. If the runner has none, the job `rust-build` says so in its first minute; the repository variable `SANDBOX_RUNNER` names another one, for example `ubuntu-24.04`.

It raises the version in `Cargo.toml`, `server/package.json`, the Compose files, the README and `docs/install.md`. The website is published with `pages.yml`: after a release, or started by hand. It shows the version of the newest published release. It reads the index of the registry that `registry` in `site/site.toml` names, and an app that stands in it can be installed from then on; while it lists none of them the store says that its first release is being prepared. `cargo xtask site --offline` asks neither. It is published once the variable `PUBLISH_SITE` of the repository is `yes`. Its first job builds with a token that only reads, its second only publishes the result. The whole way has not run on GitHub yet, 0.7.2 was still published by hand.

## A release by hand

While the other workflows are off, a version is published in this order, here with v0.7.2. The version is already in `Cargo.toml`, `.release-please-manifest.json` and the Compose files; `cargo xtask verify` compares them.

Before the tag, run the comparison of the SDK with this checkout, in the SDK that goes with the release. Nothing else runs it, and it has to pass:

```sh
ACLOUD_SOURCE=<this checkout> cargo test -p acloud --all-features --test wit_copies --test reading -- --ignored
```

1. Switch Actions on as above and switch on the two workflows. A tag starts neither of them, both are started by hand.

   ```sh
   gh workflow enable db-image.yml
   gh workflow enable image.yml
   ```

2. Push the tag, build the database image from it and wait until the run is green. The Compose file needs the database image under the same version, that is why it comes first.

   ```sh
   git push origin v0.7.2
   gh workflow run db-image.yml --ref v0.7.2 -f tag=v0.7.2
   gh run list --workflow db-image.yml --limit 1
   gh run watch <run> --exit-status
   ```

3. Build the image of a.cloud from the same tag and wait again. Images built by hand never become `latest`, only `release.yml` moves it.

   ```sh
   gh workflow run image.yml --ref v0.7.2 -f tag=v0.7.2
   ```

4. Make both packages public, once: on GitHub under the packages of the organisation, `a.cloud` and `a.cloud-db`, Package settings, Change visibility. New packages are private.
5. Check as a stranger, with an empty Docker configuration and therefore without a login. Each command must list `linux/amd64` and `linux/arm64`:

   ```sh
   export DOCKER_CONFIG="$(mktemp -d)"
   docker manifest inspect ghcr.io/a-cloud-dev/a.cloud-db:0.7.2
   docker manifest inspect ghcr.io/a-cloud-dev/a.cloud:0.7.2
   unset DOCKER_CONFIG
   ```

   Then install once as in [install.md](install.md) on a machine that never had a.cloud.
6. Only now publish the release on GitHub with the text of `docs/releases/0.7.2.md`, and switch the workflows off again.

## Release profile

Thin LTO. Fat LTO with one codegen unit was measured on 2026-12-16: `cargo xtask bench` stayed within noise (upload 1240 against 1273 MB/s, download 3200 against 3735 MB/s) and the build took twice as long.
