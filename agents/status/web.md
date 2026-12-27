# web: state of the work

Branch `platform2/after-release-web`, 27 December, 01:25 UTC, merged with b46b5c09. Newest on top.

## For main: the sign-in, bb89ac23d1a810d07642d37a04ec103d7ad9a0e5

One commit on the uploads. Main b46b5c09 is merged after it in cf6524aa; the line of the image builds there. **The measurement of the pages is running**, findings follow.

- **Rule:** only a visit to a page gets a new session and remembers the page. Every other request with an ended sign-in gets 401 without a session cookie.
- **Two tabs:** each leads to a page that was asked for, never to one a tab loaded by itself. **News stream:** 401, no cookie, however often it connects again.
- **A form with an ended sign-in:** 401 each time, nothing is saved, the page says so and keeps what was typed (browser test, now with the sign-in ended on the server instead of only the cookies removed).
- **App passwords:** nothing changes, their routes do not pass there.
- **The way back** is only ever a path of this server; a foreign host in the remembered address is cut off. Own test.
- **To know:** a tab open on a public link goes on as a guest. Over plain http the browser does not say what a request is for, so there `Accept` decides.

| Ran | Result |
| --- | --- |
| Four new server tests, seen red first (two tabs: only for the form of the address) | green |
| Server tests by name on the merged state: sign-in, second factor, single sign-on, uploads, S3, mail | 142 passed, 19 ignored |
| Unit tests of the server, clippy, `verify` | 79 passed; clean; 26 of 27 (row of `crates/s3`) |
| Browser: account, sign-in, passkey, setup, share, late answers | Chromium 20, Firefox 20 passed |
| The red one of 26 December, ten times in Firefox | 20 passed (two tests) |

**Not run:** the other browser specs on this commit, single sign-on with a real provider, the whole server suite, the IPv6 tests.

## For main: c791971bb2a7a522169d1a7833cee153045a75cb

The uploads, with 24988021 merged. Nothing red in any browser, so no further finding about main. The build of the image is yours, I committed nothing for it.

| On c791971b | Result |
| --- | --- |
| Server, without the tests that need IPv6 | 710 passed, 34 ignored |
| `files`, `s3`, `core`, `nextcloud`, `render`, `platform`, `rights`, `apps` | 1,125 passed, 10 ignored |
| Main interface, Chromium and Firefox | 140 passed; 140 passed |
| App pages, Chromium and Firefox | 143 passed; 142 passed, 1 skipped |
| Surface specs, WebKit | 24 passed, 1 skipped |
| `cargo xtask verify` | 26 of 27, only `boundaries` for the row of `crates/s3` |

- **Seen red first:** the listing that is refused, the piece that stays, other bytes in a piece (store and folder), `uploads` as a volume, two parts at once, a store that closes a resting connection, one person with twelve slow uploads, a silent HTTP/2 body. **Not seen red:** the silent HTTP/1 client (the server ended it already), small files past a slow large one, and no part larger than the share: both refine the new bound.
- **Your question about 20 seconds of rest:** joining did not survive it (stand-in with 0.3 seconds instead of 20). A piece is now read on where the connection ended.
- **Silent client:** `SERVER_IDLE_TIMEOUT`, 75 seconds, in `server/src/http/server/idle.rs`. It counted for the whole connection, so one silent upload beside other traffic over HTTP/2 stayed for ever. Now it counts for each body.
- **How large a file can be:** 214 GB on the internal server of the enterprise file (8 MB parts, 16 places), 136 GB on the public one (8 places). To make it fit, `S3_COPY_BYTES` there went from 64 to 32 MB.
- **200 MB in 20 pieces, median of 27:** 216 before, 225 ms after the hash of each piece.
- **What stays open:** a client that sends one byte a minute keeps its place; it costs only its own quarter, but four such accounts take all places.

**Not run:** a real S3 service, a real phone, several servers for files at once, the images of `deploy`, the IPv6 tests, the web unit tests (nothing under `server/resources` changed). The browsers ran against a debug build with the features of the tests.

## S3, points 4 to 6: done, 80401589885f372ce64387e190bf01092240d82a

A large file goes to the store part by part while it is hashed; pieces of an upload are objects (or files in `pieces/`) with rows in the database. Migration `0002_pieces_of_uploads.sql`: `loose_pieces`, `open_uploads`, `upload_pieces`, none part of a backup.

Your conditions:
1. **Crash.** The row comes before the first part, but it is in `loose_pieces`, not only in `open_uploads`: a large file sent without pieces has no row in `open_uploads`. The hourly sweep removes what is loose for an hour, now with its unfinished parts (seen red). `abort_leftovers` stays as second net after seven days, `Drop` is only the fast way.
2. **Size and hash.** Every body is signed with its SHA-256, so the store refuses a changed one; after `finish` and `copy` the size of the object is asked. Seen red with a store that loses one byte: it was accepted before. The hash of the whole file is worked out while it arrives. **Not done: the stored object is not read back and hashed**, that would double the traffic.
3. **Names** are random and never leave the server; every access asks for person and upload. New test, green from the start.
4. **Two uploads at once at the limit**, over two servers: stays within the space. New test, green from the start.
5. **Local disk, 200 MB in 20 pieces, median of 27 rounds, optimised build:** 195 ms before, 191 ms after; with `fsync` in PostgreSQL 193 and 195 ms. The spread is 180 to 230 ms, so: no difference.

**To know before `main`:** uploads open while 0.7.0 is replaced are dropped at the first start (the folder `uploads` is removed), clients begin them again. HEAD needs `s3:GetObject`, which reading needs already. `Blobs::adopt` keeps its old signature because `capabilities` calls it, which is not mine now. `cargo xtask verify` 24 of 25, only `boundaries` for the missing row.

| Whole suites, on 80401589 | Result |
| --- | --- |
| Server, without the tests that need IPv6 | 699 passed, 34 ignored |
| `files`, `s3`, `core`, `nextcloud`, `render`, `platform` | 1,118 passed, 10 ignored |
| Main interface, Chromium | 140 passed |
| Main interface, Firefox | 139 passed, **1 red** (below); this one alone 20 times: 20 passed |
| App pages, Chromium and Firefox | 143 passed; 142 passed, 1 skipped |
| Surface specs, WebKit | 24 passed, 1 skipped |

**Not run:** a real S3 service, a real phone, several servers for files at once as a whole, the images of `deploy`, the IPv6 tests, the web unit tests (nothing under `server/resources` changed).

**The red one is a real fault, also in 0.7.0, not mended (`account.spec.ts:72`).** Somebody whose sign-in was ended elsewhere clicks a link, signs in again and lands on Files instead of the page they wanted. Cause: every request with the ended cookie gets a new session (`server/src/identity/guard.rs`, `every_sign_in_is_listed`). If a background request of the same page answers after the redirect to the sign-in, its cookie replaces the one that remembers the page. Shown with a trial test in the server (not committed): with the cookie of `/account/security` the sign-in leads there, with the one of `/news/stream` to `/files`. No data is lost and nobody gets in who should not. That code is unchanged since 41ce283d.

**Question:** shall I mend it? Proposal: only a visit to a page gets the new session; any other request with an ended sign-in gets 401 without a session cookie. **If nobody replies I leave it,** because it is sign-in code and outside this order.

## What is left in the table, by size

| Where in `server/src` | Lines | What it decides | Belongs to |
| --- | --- | --- | --- |
| `ai/` | 1,818 | the assistant | somebody else's |
| `services/opening.rs` 27-130, `file_opening.rs` 71-108 | 142 | which app opens what, the grant with it | `core` (apps), somebody else's |
| `http/handlers/global_search.rs` 85-119 | 35 | people and files beside the index | `search` with its sources |
| `support/retention.rs` | 12 | days a deleted account is kept | `people` |

Out of the table since then: ranges and `If-None-Match`, thumbnails and pictures, S3. Larger folders that were never in it, counted and not read for this: `services/component_runtime` 5,523, `services/store` 2,322, `identity` 2,274 (sign-in, second factor, OIDC). I stop here, as ordered.

## The four mends: b74ab9b7ff77195c73753f5da071454dd642bc9b, for `main`

It lies directly on f3aba90c, without anything of step 3; verify 25 of 25 there. Merged into this branch. Each seen red first.
1. `shown()`: only a well formed `type/subtype` is shown inline, the rest is a download as `application/octet-stream`.
2. A share of a file the sharer can no longer read is listed without name, path, owner and size, and can be ended. Upstream leaves it out. The other answers keep their fields and their order.
3. No permissions named: the sharer gives what they have. **Upstream does it differently:** it then asks for everything and answers 403 when the sharer has less. Noted in the compat file as decided deliberately. Named and too many stays 403.
4. A refusal says: links turned off, no right to share with a link, no right to share the item, or more than one has. When a share is made and when it is changed. "No right to share with a link" has no test of its own.

Ran: `acloud-files` 26, `acloud-nextcloud` 223, server `nextcloud*`, `file_ranges`, `files`, `shares` 69 passed and 1 ignored, clippy. Not run: whole suites, browsers, a real phone.

## Points 1 to 3 of S3 brought in (0eb00b2e2)

A backup and the index read straight from the store. Red first with a whole server: 1 MB and 8 MB stayed behind in `copies/`, now nothing. 50 server tests (`s3_`, search, extract, backup) passed; clippy.

## Step 3, `crates/s3`: moved, interface for points 4 to 6

**`cargo xtask verify` is red here, 24 of 25,** only because `AGENTS.md` has no row for the new crate (`boundaries`, 3 findings). The file is yours; the row: ``| `crates/s3` | Files in S3: signing, reading, sending in parts, copying inside the store, and the stand-in for tests. Speaks HTTP to the configured store only. No SQL. | `base`, `files` |``, and `s3` in the row of `server`.

**Done, the move alone:** `S3BlobStore`, `S3Config`, `S3Limits`, and `acloud_s3::testing` (the stand-in). The server keeps the settings and passes the store to `files`. No new package in the lock file. S3 tests: 31 green before; after, 16 in the crate and 29 in the server with `remote_blobs` and `archive_stream`.

**Interface for points 4 to 6** (trait in `acloud_files::blobs`, `S3BlobStore` implements it). I go on with it now:
- `Name { Blob(hash), Piece(name) }` instead of the bare hash; pieces lie below `pieces/`.
- `put(name, file)`, `read(name, range)`, `fetch(name)`, `delete(name)`, `abort_leftovers(older_than)` as today.
- New: `begin(name) -> Parts`, with `Parts::send(file)` and `finish()`; dropped without `finish` it aborts. New: `copy(from, to, size)` inside the store, in parts.
- Tables as in the design you approved (`loose_pieces`, `open_uploads`, `upload_pieces`), in a new migration. The reservations of space (`upload_reservations`) came after that design and stay.

**Found: points 1 to 3 are not in 0.7.0 and not on main.** `platform2/s3-complete` (d5054b86) was marked "not for 0.7" and never merged. For installations with S3 that means: a backup leaves every file a second time in `copies/`, and the index fetches a whole long text to read its beginning. Nothing is lost or wrong. It is in now, see above.

## Step 2, thumbnails and pictures: `acloud_render`

`Thumbnails` (limits, cache, turns for each visitor), `can_thumbnail`, and the avatar and the logo are in `crates/render`. In the server: 318 lines in three files before, none now; the handlers keep headers and answers.

- **`render` still depends on `sandbox` only.** It gets the source as a future and waits for it only when the picture is not in the cache, so it knows nothing of blobs or S3.
- **Same limits, same messages, same answers.** Green before: 79 tests of the server for avatars, logo, previews, files, sharing. After: these with `s3_fetches` and `remote_blobs`, 93 passed; `acloud-render` 12 passed (two new, for avatar and logo). Clippy, verify 25/25.
- `image` is now only a crate for the tests of the server. No new crate in the lock file.
- **Wish for `AGENTS.md`:** the row of `crates/render` says "Thumbnails of PDF and text"; it is now also the cache of thumbnails and the pictures people upload.
- **Not run:** whole suites, browsers, the image of `deploy`.

## Step 1, ranges, known versions, what is safe inline: `acloud_files::delivery`

One module without HTTP types (`span`, `matches_any`, `unquote`, `shown`), used by the web, the pictures of apps in the store, thumbnails and WebDAV. The server keeps the headers: `content.rs` 248 lines before, 130 now.

- **Green before and after:** `file_ranges` (three of four, new), `files`, `file_previews`, all of `acloud-nextcloud` (223). After it also `store`, `public`, `sharing`, `version`: 157 passed, 2 ignored. Clippy, verify 25/25.
- **WebDAV answers as before. The web changes in small things,** where the two differed:
  - `bytes=-0` is now 416 and `bytes=5-2` the whole file, as RFC 9110 has it (this test was red before).
  - `If-Range` and `If-None-Match` also accept a tag marked weak by a proxy, or without quotes.
  - Thumbnails answer 304 also for a list of tags. They knew one exact tag only.
- **Left apart:** the name of the file in `Content-Disposition`. The apps rely on the form of Nextcloud, the web has its own.
- **Not run:** whole suites, browsers.

## Two mends for main: 543b7f8a

**`543b7f8acb43e06f12041ef041ba0a12f76483c6` is 873d98c2 and these two commits, nothing else.** My answers below were pushed before your order came, so I built the mends on 873d98c2 and merged them in here.

- **6b5d7254, chosen files:** an error without a code for one file (database, busy) stops the loop at once. Red first: the second of three files could not be deleted, and the third was gone all the same.
- **543b7f8a, search of the apps:** 600 a minute for each person, one counter with the search of the web. The key of the framework holds the type of the account, so the same bucket alone would have given two counters; both now count by the person (`acloud_base::searches`). Red first: no limit at all. The test reads what is left (599, 598, 597; another person 599), it does not send 601 requests.
- **`sweep_all` keeps `&Db`:** it commits after every round, so that one sweep of many shares holds no long transaction and what is done stays done when a later round fails. A `Tx` from outside could not do that.
- **Ran on 543b7f8a:** `nextcloud_search`, `file_actions`, `search`, `files`: 36 passed; clippy for `base`, `nextcloud`, `server`; verify 25/25. **Not run on it:** all whole suites, browsers.

## Your three answers: 3ba4e6ee

- **Name of the search:** "Dateien" or "Files", by the language the person last used in the web, English when none is known.
- **`resharing` is now `true`.** Over OCS the same rights count as in the web, five tests: without the right 403; more than one has 403, also when nothing is said about permissions; it ends when the first share ends, and also when only the right to share is taken. **One fault found and mended:** changing a share to more than one has answered 500, now 403.
- **Vector test:** it says why it does not run when the update script creates what is there already, and stays red for every other error. On this machine (1.0.0) it does not run; with the 0.8.4 of the image I have not run it.
- After the merge: `nextcloud*`, `file_actions`, `search`: 63 passed, 1 ignored.

## The branch after the release, all suites

| Suite | Result |
| --- | --- |
| Server, on the newest code, without the tests that need IPv6 | 589 and 104 passed, 34 ignored, nothing red |
| `acloud-nextcloud` | 229 passed |
| `acloud-files`, `acloud-core` | 569 passed, 6 ignored, **1 red** (below) |
| Main interface, Chromium and Firefox | 140 and 140 passed |
| App pages, Chromium and Firefox | 143 passed; 142 passed, 1 skipped (only Chromium composes) |
| Surface specs, WebKit | 24 passed, 1 skipped |

- **The red one, not from this branch:** `search :: vectors::an_older_vector_extension_…`. This machine has pgvector 1.0.0, the image 0.8.4. The test only writes the older number into the catalogue, so the update script of 1.0.0 creates a function that is already there. It will go red for you too as soon as the image takes 1.0.0.
- **Browsers:** the server of 18:25 UTC, this branch without the last merge (one document). The web files are those of the release run: this branch changes nothing in `server/resources`. The specs that install plugins also run test code from the release checkout, so they say less about this branch.
- **Not run:** web unit tests, `tsc`, `eslint` (no web code changed), the other crates, `clock` and `parts*`, a real phone.
- **Waiting for your word:** the rest of the table at the end, S3 points 4 to 6, design A for parts of words.

## After the release: nine steps

- **The search of the apps, e84d444a.** Desktop, Android and iOS ask `/ocs/v2.php/search/providers` and find files by name, page by page. My reading:
  - **Rights:** it goes through the same listing as every other list: own files, what is shared with the person, team folders. What is in the trash or no longer shared is not found (test). A rule against reading closes the content and not the name, as in every list today (read in the code, no test of its own).
  - **Zones:** closed outside the zone of files. The test was seen red without its door: the names came out.
  - **Switch:** off means 404, as for every route of the crate.
  - **Bound:** at most 25 a page, 1,000 in all.
  - Only files. People and entries of apps stay in the web.
- **The thinner server, first step:** what several chosen files at once need (rights of each action, what lies inside another chosen folder) lives in `acloud_files::chosen`; `file_actions.rs` translates, 206 lines before, 99 now. Answers are the same.
- **Second, a6877e52:** what goes into a download of several files (limits, names, what is left out) lives in `acloud_files::archive`; the server keeps the ZIP format and the sending. `archive`, `read_denied`: 14 passed.
- **Third:** where a file lies (`acloud_files::places`) and what the start page of Files suggests (`acloud_files::suggestions`). The start page had no test for three of its four reasons: new one in `pages.rs`, green on the old code and on the new. `pages`, `places`, `search`, `home`: 38 passed, 2 ignored. One difference: if the folders in use cannot be read, the page says so instead of leaving them out silently.
- **Fourth, fe67968a:** shares over OCS live in `crates/nextcloud`, all routes for Nextcloud clients with them; `server/src/routes/nextcloud.rs` is gone. Whether a file has a preview is asked at the `Previews` interface. Dates are counted by `jiff` (already in the crate) instead of 60 lines of our own; a day a month does not have goes on into the next month, as before (test). `nextcloud`, `sharing`, `file_zone`, `read_denied`, `iam`, `audit`: 81 passed, 1 ignored; crate, unit tests: 107.
- **Fifth:** `server/src/services/worker.rs` (245 lines) is gone: only its own tests called it.
- **Sixth, 972087b8, seen red:** an `If` header with a name as it is written (raw umlauts) was passed over whole: who held the lock got 423, and a condition in it was not looked at. Now it counts, and a header that is no text is 400. **No fault for the release:** the desktop sends such names only with a lock token it reads from a property we do not offer; its other `If` is encoded. `acloud-nextcloud`: 225 passed.
- **Seventh:** ending all expired shares, round by round, lives in `acloud_files::shares`; `sweep` tests: 6 passed, seen green before and after.
- **Eighth, both seen red, no fault for the release:** the search for people to share with (`sharees`). Somebody whose login was typed exactly was cut off when 50 others came before them by name; now they always stand in `exact`. `page` was not looked at: every page was the first. The apps only ask for the first today. Server `nextcloud*` and `sweep`: 43 passed, 1 ignored.
- **Ninth, facts from the clients:** I read what desktop, Android and iOS take from capabilities, status, login flow, sharees and the headers of an upload. **Nothing found that breaks one of them.** New in `docs/nextcloud-compat.toml`, each with a test, all green on the old code: the 20 fields of the capabilities without which Android drops the answer or iOS cannot read it; times with a fraction from iOS; a deletion "without the trash" (desktop, only for encrypted folders) still goes to the trash; a chunked upload of Android that breaks off and goes on, and one of iOS that replaces a version.
- **Question:** the capabilities say `resharing: false`, so the desktop offers nobody to pass a share on, though our web can. I leave it `false` unless you say otherwise.
- Run for the first two: server `file_actions`, `files`, `nextcloud_search`, `file_zone`, `nextcloud_off` (32), core `chosen` (2 new), `clippy` of `files`, `nextcloud`, `acloud`, `verify`.
- **Question:** the provider is called "Files" in every language, because these answers do not look at a language yet. Taken unless you say otherwise.
- The first server run on 3d77134c had 3 red: `recorded::every_excused_change…`, mended by you in 6ccbdcad, and two of `language_file` that need the built web files.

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
| `support/retention.rs` | days a deleted account is kept | `people` |
| `support/content.rs` 104-190 | ranges, `If-None-Match`, what is safe to show inline; `crates/nextcloud` has its own | one place for both, your word |
| `services/thumbnails.rs`, `support/thumbnails.rs`, `support/pictures.rs` | drawing, limits, cache of pictures | `render` |
| `services/s3.rs`, `s3/` | the S3 store | a crate of its own, with S3 points 4 to 6 |
| `http/handlers/global_search.rs` 96-125 | people and files beside the index | `search` with its sources |
| `services/opening.rs` 27-130, `file_opening.rs` 71-108 | which app opens what, the grant with it | `core` (apps), somebody else's |
| `ai/` | the assistant | somebody else's |

Done and out of the table: the five of `files` and `services/worker.rs`. What is left belongs to somebody else or waits for your word.
