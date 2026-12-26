# web: state of the work

Branch `platform2/nextcloud`, 26 December, 19:20 UTC. Newest on top.

## The run that counts: ee913b24, everything green

aa0af2d0 is ee913b24 with my status file as the only difference. Every test process made its own new database.

| Suite | Result |
| --- | --- |
| `tsc`, `eslint` | clean |
| Web unit tests | 1,672 passed |
| Main interface, Chromium | 140 passed |
| Main interface, Firefox | 140 passed |
| App pages, Chromium | 143 passed |
| App pages, Firefox | 142 passed, 1 skipped |
| Surface specs, WebKit (`surface*.spec.ts`) | 24 passed, 1 skipped |

Nothing was red, and nothing was run a second time. The skipped one is `surface-writing.spec.ts:88`: only Chromium lets a test compose letters. The limit of time in WebKit held (41 ms, 50 allowed).

**Not run by me on this state:** the server suite and the other crates (yours, as ordered), the rest of the app pages in WebKit, a real phone. My run on 2e8bdcc4 was stopped as ordered: 1,672 web unit tests had passed there, the browser suites were not finished.

**After the release, on `platform2/after-release-web`:** the search of the phone and desktop apps is built (files only, tests written, zone test seen red without its door); of the thinner server the first step in `files` is written and not compiled yet. Both are pushed there when they are green.

## Shares over OCS, for the release: two commits, both seen red

- **41a7f6fe, the order:** a date that is none answers 400 and changes nothing. Two more of the same root:
  - **An empty date did not clear the limit.** The framework makes "nothing sent" of an empty text, so the desktop client, Android and iOS got "ok" and the limit stayed. Now it goes.
  - **Making** a link with a date that is none made one without a limit. Now 404 and no link, as upstream (`ShareAPIController.php`, createShare; nextcloud/server 49144f45).
- **32ccf1dc, found beside it:**
  - An empty password took no password away, for the same reason.
  - **iOS could change nothing on a link with a password:** it sends the shown text back with every change, and we refused it as too short. Now that text keeps the password. On a link without one it is still refused.
- Run: `nextcloud`, `nextcloud_shares`, `sharing`, `file_zone`, `read_denied`, `iam`, `audit` of the server 75, 1 ignored; after the last change `nextcloud_shares` 5; `clippy` of `acloud`; `verify`.

## Before that

1e48431c (whole list, one query), c92be603 (a search not understood is 400: Android took an empty answer for "all deleted" and removed its downloaded copies), 35b808b5, da9d0d03, 1572ce0e (`badge_news` from 50 addresses; `.well-known` with the switch off is 404 at the end of the way).

Whole suite on c0c50e16: 2,174 passed, 19 failed, all because this machine has no IPv6: `component_http::clock` (6), `parts` (4), `parts_changes` (5), `parts_news` (1), `parts_outgoing` (3). Beside it `acloud-runtime ready::tests::a_folder_that_forbids_running_code_is_not_used`: it expects `/proc` to be `noexec`.

## Browser suites and web tests, on 32ccf1dc (trunk 21474dab)

| Suite | Result |
| --- | --- |
| `tsc`, `eslint` | clean |
| Web unit tests | 1,669 passed, 1 file red; after the mend 1,671 passed |
| Main interface, Chromium | 128 passed, 8 red, 4 not reached; after the mend all 12 pass (rerun alone) |
| Main interface, Firefox, helper mended | 139 passed, 1 red; after the mend it passes (rerun alone) |
| App pages, Chromium | 143 passed |
| App pages, Firefox | 142 passed, 1 skipped |
| Surface specs, WebKit | first run (`surface.spec.ts` only) 6 passed, 1 red; second run (all three files) 24 passed, 1 skipped |

**No red one was a fault of the product.** The causes:
- **8 red and the 4 behind them, one cause, b04d4b84:** since dbac6526 a registry is added in a dialog and its sync answers with a redirect. The browser tests still looked for the open form and for a 200: `about`, `app-settings`, `earlier-edition`, `plugin-engine`, `plugin-page`, `plugin-together`, `store-gallery`, `surface-sign-in`. The one of Firefox (`plugin-engine`) is the same.
- **`catalogueText.test.ts`:** read the catalogue of rights where it lay before the split. You had mended it too (14b19c64).
- **My own miss:** after merging 21474dab `crates/nextcloud/tests/dav/search.rs` did not compile; I had run `clippy` for `acloud` only. Mended in 8fd63eec, by you in 64d89d0b. `acloud-nextcloud` then: 222 passed.
- **WebKit `surface.spec.ts:31`:** a limit of time, 56 ms for a key where 50 are allowed; 45 ms in the second run. Known on this machine.
- The first start of Firefox failed because the preview server of the run before had not ended yet: my script, not the tests.

## The server thinner: what still decides something (for after the release)

| Where in `server/src` | What it decides | Belongs to |
| --- | --- | --- |
| `http/handlers/file_actions.rs` 101-182 | which of the chosen lie inside others, what each action needs as rights, one transaction per file | `files` |
| `support/archive.rs`, `archive/` (all) | plan of a ZIP, limits, names, what is left out | `files` |
| `support/places.rs` 8-22 | where a file lies as seen by a person | `files` |
| `http/handlers/files_home.rs` 51-114 | folders in use, suggestions and their reason | `files` |
| `console/unreachable.rs` 36-48, `sweep.rs` 14-50 | rounds of ending shares, days kept | `files`, `core` |
| `support/retention.rs` | days a deleted account is kept | `people` |
| `support/content.rs` 104-190 | ranges, `If-None-Match`, what is safe to show inline; `crates/nextcloud` has its own | one place for both, your word |
| `services/thumbnails.rs`, `support/thumbnails.rs`, `support/pictures.rs` | drawing, limits, cache of pictures | `render` |
| `services/s3.rs`, `s3/` | the S3 store | a crate of its own, with S3 points 4 to 6 |
| `http/handlers/global_search.rs` 96-125 | people and files beside the index | `search` with its sources |
| `services/opening.rs` 27-130, `file_opening.rs` 71-108 | which app opens what, the grant with it | `core` (apps), somebody else's |
| `ai/` | the assistant | somebody else's |
| `services/worker.rs` (245 lines) | nothing: used by nobody but its own tests | delete |

I would move `files` first, from top to bottom, on `platform2/after-release-web`.

## Next

The browser suites, then `platform2/after-release-web`: search of the apps, facts from the clients. No questions open.
