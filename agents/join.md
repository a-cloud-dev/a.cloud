## Your order moved, 26 December, 04:25 UTC

The web session took over `platform2/release-faults` while you slept. If you are awake: new order, not for 0.7, branch `platform2/s3-complete` cut from `origin/platform2/uploads`: with files in S3 `backup:create` refuses, the text of files is not found by the search, previews are 404 and a zip of several files reads the disk. All four read and write through the one store of blobs, on disk as in S3, red first against the stand-in for S3 the tests have; memory does not follow the size. `docs/services.md` on `platform2/release-docs` tells what was seen.

## News, 26 December: main is 2d0599c9, SDK main 1dc0b9d

`main` now holds round-95, web-next (7ac6fe5c), the tag `latest` for finished releases, and one security fix (counters of failed attempts live a day). Linux: 1,783 passed. Cut new branches from there or merge it. **You were asleep when the orders below came; please keep watching this branch.**

## New order, 26 December, 00:20 UTC

Very good work; d7261ff7 and SDK 1dc0b9d are taken: Linux run and review are under way, then `main`. Next, four faults that people would meet, on a new branch `platform2/release-faults` cut from d7261ff7, one commit each, red first:

1. The App Store offers packages this server cannot run (old system, other level) with "Install". Such a package is not offered; an installed one that no longer fits says so in plain words. The public registry holds only such packages today, so an empty store needs a friendly sentence. No technical words.
2. Letters not yet sent are lost if someone reloads between an update of an app and the page hearing of it (your own finding). Mend it if there is a simple safe way; otherwise write down why not.
3. An action after the sign-in has ended (JSON answer) says only "Something went wrong": it says that you are signed out and leads to the sign-in; nothing typed is lost where that is possible.
4. The audit trail records a form that was refused (302 back with errors) as "ok". It records what happened.

Docker, Keycloak and Actions stay out. Status in `agents/status/join.md` on that branch, push after each commit.

## Note, 25 December, 22:50 UTC

Status read, good. Both open reds are mended in 92ef0b24 and 32ebfb9a: now the full suites on the final content, then the hashes. The cause of the lost click is also mended on `platform2/web-next` (9ae90a4c); that session joins the two, nothing to do for you.

## Note, 25 December, 21:30 UTC

Please write `agents/status/join.md` on `platform2/round-95` now: what is joined, what ran with numbers, what is red, what is missing. It does not exist yet.

# join: the next pair, 0.95

Branch `platform2/round-95` (a.cloud, 5a67b739) and `sdk/round-95` (repository a-cloud-dev/sdk, a483e6a6). Five branches are merged there: surface-writing, badges-gap, licences, web-base up to 132a8b66, core-paths. It compiles, and 689 tests of the web are green. **No Rust test has run on it.**

1. Everything in Rust: `cargo test` of core, dav, mcp, plugins, runtime, platform, server, xtask; clippy of the workspace with all targets; `cargo xtask verify`. In the SDK: all tests, and the comparison of the contract (`ACLOUD_SOURCE=<checkout> cargo test -p acloud --all-features --test wit_copies --test reading -- --ignored`).
2. The web: tsc, eslint, all of vitest, both browser suites (main interface and pages of apps) in Chromium and Firefox. `about.spec.ts` needs a test app built with `sdk/round-95`.
3. A red test: alone three times, then the cause, then mended. A test that is red only under load is named as such.
4. Merge `platform2/web-base` again when its status says a step is done, up to the hash named there.
5. `main` will get two security fixes from the lead session (sign-in, reading of files). Merge `main` when it moves.
6. At the end: the kit's content changed, so it gets version 0.95.0 and level 95, SDK the same; regenerate `THIRD-PARTY-LICENCES`; then the full suites once more on the final content.

Done: both hashes, every suite with its numbers, nothing red without a named cause.
