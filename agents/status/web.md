# web: state of the work

Branch `platform2/nextcloud`, 26 December, 17:30 UTC. Merged with the trunk 21474dab (07b41d9e).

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

## Running now, on 32ccf1dc

Web unit tests, `tsc`, `eslint`, then main interface and app pages in Chromium and Firefox, surface specs in WebKit. **Not run:** the whole server suite on this state (I stopped it for this order), a real phone.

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
