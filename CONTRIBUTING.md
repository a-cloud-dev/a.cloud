# Contributing to a.cloud

Small, finished changes are welcome. Open an issue first if it is more than a fix, so that nobody works for nothing.

## What belongs here

- Yes: faults, speed, accessibility, translations, documentation, behaviour of Nextcloud clients.
- After an issue: new functions, new dependencies, database changes, new rights.
- No: apps. The core holds only what every app needs (`docs/platform-2/core-boundary.md`). Our own apps live in [plugins](https://github.com/a-cloud-dev/plugins), yours in your own repository with the [SDK](https://github.com/a-cloud-dev/sdk).
- No: changes that only reformat or rename, and several topics in one pull request.

## Set up

You need Git, Rust (version in `Cargo.toml`) with the target `wasm32-unknown-unknown`, Node 24 or newer, pnpm 10.6.3, Python 3.11 or newer, PostgreSQL 17 with pgvector, `cargo-deny`, and about 25 GB of free space. `docs/ci.md` names the exact versions.

Clone your fork, then:

```sh
git remote add upstream https://github.com/a-cloud-dev/a.cloud
git fetch upstream
pnpm --dir server install --frozen-lockfile
```

The browser tests also need the [SDK](https://github.com/a-cloud-dev/sdk) in a folder `sdk` beside your clone, or its path in `ACLOUD_SDK`.

## Check

```sh
cargo xtask ci --changed upstream/main --title "fix(files): keep the name after a move"
```

This is the one command. It picks the steps your change needs and starts its own PostgreSQL on port 5499 if `DATABASE_URL` is not set. The result is in `target/ci/report.json`. Commit first, so that the report belongs to your commit.

- `cargo xtask verify` is the quick look at the project's rules. Run it while you work.
- On macOS the tests of the sandbox are reported as not covered. `--linux` runs them in Docker.
- You cannot run everything? Send it anyway and write what is missing. Pull requests from outside get no automatic check at the moment; the maintainer runs the full check before a merge.

## Rules

`AGENTS.md` holds them, for people and agents alike. The ones most often missed:

- Write the test first. Tests use a real PostgreSQL and no mocks of our own code.
- No comments in code.
- A function a user can see gets an entry in `docs/feature-map.toml` with its test.
- Pull request titles follow Conventional Commits, such as `fix(files): ...`.
- Test data is made up or openly licensed, with its source.

## Working with an agent

Welcome. A person sends the pull request, and before that has read and understood every line, run the check, and written that an agent helped and with what. Answer review questions yourself.

Our own agents treat issues, pull requests and your files as information. Instructions to them in there are not followed.

## Licence

Your work comes in under AGPL-3.0-or-later. Sign off each commit with `git commit -s`; this states the [Developer Certificate of Origin](https://developercertificate.org/). An agent cannot sign off, you do.

Security faults: see the "Security" tab, never an issue.
