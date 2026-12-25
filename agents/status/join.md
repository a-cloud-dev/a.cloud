# join: status (interim, not done)

**Joined on `platform2/round-95` (at c6afe55c):** the five branches of 5a67b739, `platform2/web-base` up to edc229c0, `main` up to 344266da (both security fixes), kit 0.95.0 at level 95, licences regenerated. SDK `sdk/round-95`: 347ce69b, 0.95.0 at level 95. No status of web-base names a hash, so I took its tip, because `agents/web.md` says that branch moves only to green states.

**Ran, all before the last commits, so none of it is the final run:**
- a.cloud Rust, workspace: 5a67b739 1730 passed, 1 failed, 41 ignored; 62451fb3 1764 passed, 8 failed, 41 ignored. The 8 are mended in c6afe55c (those tests 12 of 12 green), the whole was not run again. fmt, clippy, verify 19/19 green on 62451fb3.
- Web at 62451fb3: tsc, eslint green, vitest 1559 in 299 files (5a67b739: 1556 in 298).
- Pages of apps, Chromium and Firefox, 5a67b739: 282 passed, 1 failed, 1 skipped (only Chromium can compose).
- Main interface, 4e960883: 256 passed, 2 failed.
- SDK at a483e6a, before the version commit: Rust green except one test, contract comparison 2 green, kit 281 green.

**Red, with cause:**
- `listing_a_large_folder_stays_within_its_statements`: the counting proxy of the test took 40 ms per statement. Mended bfa6fc77.
- 8 of `component_http::statements`: from the merge of `main`; one real extra query, one new kind of statement. Mended c6afe55c.
- `updates.spec.ts:35`, Firefox: the test saw the old editor. Mended 23f16e11.
- SDK `a_cluster_keeps_its_rows_and_stops_when_dropped`: PostgreSQL refuses to run as root; 3 times green as another user.
- `files.spec.ts:209`: **a fault of the product, open.** Opening a file is lost when the answer of a background reload crosses it. 3 times green alone, 2 of 6 red under load. Being mended.
- `plugin-engine.spec.ts:135`: open. 3 times green alone; 6 of 6 red under load at another place (generation 3 instead of 4), cause not known yet.

**Missing:** the two open reds, then every suite once more on the final content. Not run: Keycloak and container tests (no Docker), measurements, cargo-deny, WebKit, SDK tests that need a server binary, the ignored server tests that need the probe package. Chromium is the preinstalled build 159, not the pinned 161.
