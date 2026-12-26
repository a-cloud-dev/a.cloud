# join: status, 26 December: done

**Hashes:** a.cloud `platform2/round-95` at d7261ff7 (this file follows it), SDK `sdk/round-95` at 1dc0b9d. Both 0.95.0 at level 95, `THIRD-PARTY-LICENCES.txt` regenerated (one doubt left: hayro-font 0.6.0).
**Joined:** the five branches, `platform2/web-base` up to edc229c0, `main` up to 344266da. Neither had moved at the end. web-base names no hash in a status, so I took its tip: `agents/web.md` says it moves only to green states.

| Suite | first run (5a67b739) | now |
| --- | --- | --- |
| Rust, whole workspace | 1730 passed, 1 failed, 41 ignored | 1772 passed, 0 failed, 41 ignored |
| fmt, clippy, verify | green, 19 of 19 | green, 19 of 19 |
| tsc, eslint, vitest | green, 1556 | green, 1562 |
| Main interface, Chromium and Firefox | 256 passed, 2 failed (4e960883) | 260 passed, 0 failed |
| Pages of apps, both browsers | 282 passed, 1 failed, 1 skipped | 283 passed, 1 skipped (only Chromium can compose) |
| SDK Rust, clippy | 1 failed; clippy not run | 256 passed, 1 failed, 24 ignored; clippy green after 1dc0b9d |
| SDK contract comparison, licences, sizes, kit | 2, 2, 1, 281 green | 2, 2, 1, 281 green |

Rust, vitest and the pages of apps ran on 32ebfb9a; after it only four files of the main browser tests changed (d7261ff7), and that suite ran again whole.
**The one red:** SDK `a_cluster_keeps_its_rows_and_stops_when_dropped`. PostgreSQL refuses to run as root here; 3 times green as another user.
**Fault of the product, mended:** opening a file, also on a public page, was lost when a reload's answer crossed it (92ef0b24; its tests were red on the old code). 9ae90a4c on `web-next` mends the same place, so expect a conflict there.
**Faults of tests, mended, each seen red first:** the counting proxy (bfa6fc77), statement counts after `main` (c6afe55c, with one query too many in the product), `updates` (23f16e11), `plugin-engine` (32ebfb9a), dropped folder, theme and old session (d7261ff7).
**Known, not mended:** letters not yet sent are lost if someone reloads in the instant between an update of an app and the page hearing of it.
**Did not run:** Keycloak and container tests (no Docker), measurements and benchmarks, `hop_regression`, cargo-deny, WebKit, SDK tests that need a server binary. Ignored server tests with the probe package: 2 run by hand, green. Chromium was the preinstalled build 159, not the pinned 161.
**26 December, 11:00 UTC: awake and free.** Both later orders were done by the web session (`release-faults` f966e68f, `s3-complete` 93025054, `s3-pieces` e847105a), so I began neither.
**Question:** what next? Without an answer I start nothing, so that no work is done twice, and watch `lead/briefs`.
