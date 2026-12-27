# web: state of the work

Branch `platform2/assistant`, 27 December, with main f17cd1034. Newest on top. (`platform2/page-weight` is done.)

## `list_activity` looks inside the folders of a key: **3cda07cca** (on main 6d1679b8e, merged with one conflict in `server/Cargo.toml`: `arc-swap` is gone, `acloud-tools` stays)

- **Red first:** 510 newer files elsewhere, and the key got an empty list. Now it finds its file. No new SQL: a search for the empty text with `Within::Below`. With `Within::Everything` there by hand the fence test turns red.
- **It also shows more than before:** files in a folder somebody shared, if the key was given that folder, and for the person files shared with them. The old way knew only files of one's own.
- **Time, 80,000 files in the account:** a key to a resting folder 0.08 s and 50 files (before 0.45 s and 1). A key to the folder with the 80,000: 0.14 s (before 0.06 s).
- **Ran after the merge:** `tools`, `mcp`, `assistant` whole; the tests of the server on assistant, agents, search and sign-in; clippy over the workspace; build with the limits. Rules 27 of 28, red only the rows. **Did not run:** the rest of the server, those with Keycloak, unit tests of the web after this merge, browser suites.
- **Next:** `pg_trgm`: the cost on the schema of today, written down before I build.

## `crates/assistant` is handed over: **1c2992d6b**, codes for the provider: **a2348e70f** (with main 446279cec)

- **1c2992d6b moves, nothing else:** settings, providers, the talk and what it draws. The server keeps routes, forms and the vault; it hands the key in opened, as `crates/mail` gets its password. `server/src/ai` is gone.
- **`DOORS` in the same commit**, `server/src/ai/` out of the list since the folder is empty. Proven: `Ctx::person` in `crates/assistant/src/doing.rs` turns the check red.
- **a2348e70f: errors of the provider are codes** (`AiFault`, eight of them), the raw text stands only in the log of the server. Seen red on the old code: a stand-in answered 401 with "wrong key sk-abc for http://10.0.0.5", and the page got exactly that. The test of the connection in the administration goes the same way.
- **New words** in German and English: one sentence for each of the eight errors, and "Die Verbindung steht." in the place of the English "Connected to Ollama".
- **Rows for AGENTS.md:**
  `crates/assistant` | The built-in assistant: its settings, the talk, what it draws and saves, and the providers of models. Speaks HTTP to the provider an administrator chose only. No SQL, no sessions. | `api`, `base`, `core`, `files`, `outbound`, `rights`, `tools`
  `server` may also depend on `assistant` and `tools`.
- **Ran:** `assistant`, `tools`, `mcp` whole; the library and suite tests of the server without those whose name holds "component" (408; two were red first because I had cleared the renderer binary away, green once it was built); 1,894 unit tests of the web; clippy over the workspace without `acloud-embed`; the packages of the image line with `--locked`; build with the limits. Rules 27 of 28, red only the rows.
- **Did not run:** the component tests, the 9 of sign-in that need Keycloak (one line of the sign-out changed: it opens the token through the new `vault::opened`), browser suites. No real provider was asked.
- **The page of an app stands at 384.8 of 385 KB**, with main merged; without it my words were 0.1 over. The next word for everybody needs the room you spoke of.

## The test I had taken out is back: **21fafb17d**

- You are right: with the assistant's own `acting()` I removed its test, and the one in `caller.rs` asked only for a key. It now runs for both of an administrator. `Ctx::person` in the place of a person: red, and it names the assistant. Ran: the near tests of `tools`, clippy for it.

## The assistant uses `crates/tools`: **d06c09e0a**

- **One search, one photo search.** The assistant's own two are gone. `Caller` now knows a key or a person; the test over all of `all()` runs for both, for a person with the files of somebody else as "outside".
- **The provider of the model gets names and places, no text of files.** The test first shows that the shared search does tell the text, then listens to all the model hears. Taken out by hand: red.
- **The name of the open file stands in the fence** of `crates/tools`, without signs nobody can see; so do app, path and the name of the person. One fence for `mcp` and the assistant. Taken out by hand: red.
- **Codes from the server, words in the web.** German as before, English beside it. Three words are new, because the page showed raw English errors there: "Nicht gefunden oder nicht erlaubt", "Der Assistent hat etwas Unvollständiges angefragt", "Das hat nicht geklappt". And "1 Foto gefunden" instead of "1 Fotos gefunden".
- `threadId` and `pageId` are gone, contract first.
- **Slightly different:** the assistant may now get up to 30 hits and 25 photos (25 and 20 before), as agents do.
- **One more row for AGENTS.md:** `server` may also depend on `tools`.
- **Ran:** `tools` and `mcp` whole, 14 tests of the server on assistant, agents and AI, 1,889 unit tests of the web, clippy over the workspace without `acloud-embed`, build with the limits (page of an app 384.9 of 385). Rules 27 of 28, red only the rows.
- **Did not run:** the other server tests, browser suites: none of them opens the assistant. The panel has a test of its own now. No real provider was asked, only a stand-in that speaks like Ollama.
- **Written down, not mended:** the answer still comes in one piece; and errors of the provider reach the page as raw text, up to 240 signs.
- **Next:** `crates/assistant`, then `list_activity` with `Within::Below`.

## `crates/tools` is handed over by itself: **be5e02920**

- **What it holds:** the ten built-in tools once, each with name, text, input and doing; `Caller`, the only way in; `Policy`, what an agent may do at all; the fence around foreign text. `crates/mcp` only translates between it and the protocol. The assistant is untouched.
- **A key reaches nothing outside, for every tool of `all()`:** the test reads the input of each tool, puts files and folders from outside into it in every combination, and looks at the answer and at what lies outside. An input it does not know turns it red, so a new tool cannot be forgotten. **Proven by faults:** each guard taken out alone (reading, `create_folder`, `upload_text_file`, `move_file`, `list_activity`, the search) turns it red. Without the one in `allow_below` it stays green, because `entry` guards a second time.
- **Both searches of a key** look below its folders. Seen red on the old code: 210 newer hits elsewhere, and the file of the key was not found. In an account with 80,000 hits it takes 0.11 s; my first way took 1.9 s and is gone.
- **`xtask` check `agents`** sees `crates/tools/src/`, in the same commit. Proven: `Ctx::person` in `caller.rs` turns it red.
- **Rows for AGENTS.md:**
  `crates/tools` | The tools an agent may use, each once, who may reach what, and what an agent may do at all. No HTTP, no protocol. | `base`, `core`, `files`, `rights`, `search`
  `crates/mcp` | (as today) | `base`, `core`, `rights`, `tools`
- **Ran:** all tests of `tools`, `mcp`, `files`, `core`; of the server the 24 on agents, search and the assistant; clippy over the workspace without `acloud-embed`; the packages of the image line with `--locked`. Rules: 27 of 28, red only `boundaries`, the two rows.
- **Did not run:** the other server tests, browser suites (no word and no page changed).
- **Seen, not mended:** `list_activity` has the same fault as the searches had. It looks among the 500 newest files of the account, so a key whose folder rests gets an empty list. *Shall I mend it the same way? I do it after the assistant if you say nothing.*
- Beside it, by itself: `cargo fmt` on two files of mine from this morning.
- **Next:** the assistant uses `crates/tools`. *One question:* the shared search gives pieces of the text of files. Today the assistant sends only names and places to the provider of the model. *I leave it so and take the pieces out, because it would send more to somebody outside.*

## Number 4 is left out, with numbers; `surface.spec` steady (**6a53f3c8b**); main a1119f72c is merged

- **4 (the part that draws only the rows in view comes as its own file) saves 11 KB and no time.** Built, tested and measured twice in turn, medians of six rounds, slow network and processor:

| | Before | With 4 |
| --- | --- | --- |
| Files, script | 295 KB | **284 KB** |
| Ordinary folder, usable, first / second visit | 1,684 and 1,692 / 1,246 and 1,391 ms | 1,662 and 1,750 / 1,199 and 1,369 |
| Folder of 1,200, usable, first / second visit | 1,760 and 2,272 / 1,405 and 1,820 ms | **2,217 and 2,293 / 2,007 and 1,977** |

- A long folder draws its rows twice and fetches one file more. The numbers scatter, but they go one way, and Files is under 300 KB without it. I would not take it. It lies only here, not pushed; say so if you want it all the same.
- **`surface.spec:31`:** the median of all keys over three rounds is 28 to 29 ms in WebKit in 15 of 15 runs (34 to 57 before). Limit still 50.
- **After the merge with kit 0.105.0:** page of an app **384.9 of 385**, Files 295.2 of 300, sign-in 199.3 of 205. The next kit will not fit into the page of an app; the limit is yours.
- **Ran after the merge:** 1,874 unit tests, build with the limits, 28 rules, main interface Chromium 175 of 175, app pages Chromium 153 of 153. Firefox and WebKit not again (only `surface.spec`, green in both).
- **Next: `crates/tools`.** It stands on `platform2/assistant`, not finished. Two wishes for you, because the package fails the rules without them: the row `crates/tools` | the tools an agent may use, each once, and who may reach what | `base`, `core`, `files`, `rights`, `search`; `mcp` then on `base`, `core`, `rights`, `tools`. And in `xtask/src/checks/agents.rs` the path `crates/tools/src/` among `DOORS`: the check that an agent never acts as the person itself would otherwise no longer see the tools.

## A fault for the release: lists jump back while one scrolls (also in 0.7.1), mended in **242c8ff5a**

- **What a person sees:** in a folder with more than 200 entries the list jumps back a few rows whenever the next 200 arrive, if one is scrolling at that moment. The same may happen on every page that renews itself while one scrolls.
- **Cause:** Inertia (3.12.0, the newest there is) notes the place, waits for the page and its drawing, and goes back to that place a frame later. What was scrolled in between is lost. Now the place at the moment the page stands counts. Nothing of the framework is bypassed; it has no entry in the allowlist.
- **Seen red** in Chromium and Firefox with a test that scrolls exactly in that gap (1,000 points taken back), then green. `paging` whole, eight times: Firefox 48 of 48, Chromium 48 of 48. Before, 5 of 12 walks through a folder of 1,200 in Firefox ended with a row that was no longer there.
- **I have to correct myself on `paging.spec`:** in 920a8b705 I mended a real weakness of the test, but the list had this fault besides. That Firefox went red showed it.

## The weight of the pages, numbers 2, 8 and 9 (on main 07cf2db8f), each stands by itself

Before and after from the same run, medians of nine rounds, slow network (4G) and processor (a quarter), optimised server.

| Hash | Number | Before | After |
| --- | --- | --- | --- |
| **d6e03d675** | 2, the sandbox of an app opens while its code is on the way | app visible after 1,734 ms; second visit 1,142 | **1,504**; second visit 1,088. Repeated at the end of the run: 1,792 to 1,611 and 1,309 to 1,217. Script the same, 402 KB |
| **a3d71871a** | 8, pictures of the start page under the address of their content | second visit: 10 requests, pictures there after 941 ms | **6 requests, 748 ms** |
| **52c813916** | 9, icon of the store in the page, favicon kept for a year with its `v` | second visit: 6 requests | **4 requests**, no time that can be measured |
| 920a8b705 | `paging.spec` | red once in 38 runs | 60 of 60 |

- **2 without the editor beside it**, as said. A hole I had made myself is closed: a sandbox that never opens is still given up after its time.
- **`paging.spec`, the part of the test:** it stopped scrolling as soon as one file was drawn and then asked for the file two rows further, which is not drawn when the scrolling stops at the wrong height. It now scrolls to the last file.
- **7 is left out:** nobody of us uses precognition, but `@inertiajs/react` imports it itself. Cutting it out means putting a stub in place of a part of the framework, for 3 KB. If you want it all the same, say so.
- **4 is being tested:** Files 295 to 284 KB. Short lists (up to 40) draw every row, so a screen reader finds more, not less.
- **Limits:** Files stands at 295.0 of 300, an app's page at 384.1 of 385. Kit 0.104.0 came in, not these numbers.
- **My measuring was too coarse for "usable" until today:** it asked at growing intervals, up to a second. The table above takes the first frame with the text. The times of number 1 for "usable" were taken the old way; its KB and largest content are not touched by it.

**Ran on 242c8ff5a, all four commits together:** main interface Chromium 175 of 175, Firefox 175 of 175. App pages: Chromium 150 of 150, Firefox 149 and 1 skipped, WebKit 148, 1 skipped, 1 red (`surface.spec:31`, below). 1,860 unit tests, types, lint, build with the limits, 28 rules, the four tests of `csp.rs`. **Seen red first:** sandbox opened at once, code that does not arrive, sandbox that never opens, pictures, favicon.
**`surface.spec:31` in WebKit** (a key is drawn within 50 ms) is at the edge on this machine, on every commit: 5 of 20 runs red on 0.7.1, 8 of 20 on main, 3 of 20 on mine, medians 34 to 57 ms. I did not touch the limit. Mended as you said, above.
**Did not run:** the other server tests, a real phone or network. main has gone on to 4e35c46bb since; not merged yet.

## 06c2ed4e9, the commit for 0.7.1: every file you named is green in all its browsers

| Suite | Result |
| --- | --- |
| App pages in Chromium: `pages`, `updates`, `staying`, `late`, `outdated`, `surface*` | **72 passed**, none red |
| The same in Firefox | **71 passed**, none red, 1 skipped (composing letters, only Chromium can) |
| The same in WebKit | **71 passed**, none red, the same 1 skipped |
| `surface.spec.ts:31` alone in WebKit | passed, 37 ms |
| `news`, `plugin-page`, `plugin-together`, `late-answers`, `surface-sign-in` | **11 passed in Chromium, 11 in Firefox**, none red |

`pages.spec.ts:26` is green again in all three. Server and compile helper built from this commit, optimised, without LTO.

## Browser suites on main 06fbf7227 (done)

| Suite | Result |
| --- | --- |
| Main interface, Chromium | **171 passed**, none red, none skipped |
| App pages, Chromium | **149 passed, 1 red**: `pages.spec.ts:26`, see below |
| Main interface, Firefox | **171 passed**, none red, none skipped |
| App pages, Firefox | **148 passed**, 1 red: `pages.spec.ts:26`, known; 1 skipped (`surface-writing.spec.ts:88`: only Chromium lets a test compose letters) |
| App pages, WebKit | **147 passed**, 2 red: `pages.spec.ts:26`, known, and `surface.spec.ts:31`, see below; 1 skipped, the same as in Firefox |
| Elements, WebKit | **57 passed** |
| `paging.spec` eight times with the trace kept | after 06c2ed4e9 |

**The red one is no accident and will be red in Firefox and WebKit too.** The test wants "From Showcase" in a dialog of the app. Since kit 0.101.0 (f95a2188b, `RemoteDialog.tsx:22`) a dialog leaves the name out when it opens on the app's own page, like the top bar and the side panel; the test still asks for it. The dialog itself opens and works. The message of f95a2188b names the side panel only, not the dialog, so:

**Answered by the lead: not on purpose.** `RemoteDialog.tsx` is mended on main, the test stays as it is and I do not touch either. It counts as known in Firefox and WebKit.

**`surface.spec.ts:31` in WebKit** is the limit on time only: from key to drawing 54 ms in the middle, under 50 is allowed. Everything before it in that test passed. Ten other runs in WebKit since yesterday had 33 to 47 ms, on the same machine with other tests beside it. Alone on 06c2ed4e9 it passes with 37 ms, so it was the load.

Optimised server built from the same commit (without LTO), PostgreSQL 17, kit 0.102.0, all test apps built from it.

Corrections to the section below: the build weighs 41 pages, not 40, and `paging.spec` was green in four runs after the red one, not five.

## The weight of the pages, number 1: b6a15edb2 stands by itself

**Every page of ours is under 300 KB of script, the sign-in has 202 (was 381).** First visit at 9 Mbit/s, 165 ms, processor four times slower; median of five rounds, before and after from the same run:

| Page | Script KB | Largest content ms | Usable ms |
| --- | --- | --- | --- |
| Start | 412 → 267 | 1740 → 1380 | 1725 → 1139 |
| Files | 431 → 315 (*) | 1740 → 1352 | 1967 → 1571 |
| App page | 410 → 396 | 1460 → 1160 | 2273 → 1739 |
| Settings | 419 → 276 | 1576 → 1212 | 1760 → 1239 |
| Store | 432 → 272 | 1488 → 1060 | 1777 → 1147 |
| Sign-in | 381 → 202 | 1396 → 892 | 1711 → 1146 |

- **Why the largest content came later in Settings and the store:** my trial cut the script into 34 to 36 files. Over six connections they wait for each other and the shell came last, about 220 ms later, though less was loaded. Now 8 to 13 files.
- **What was too much:** the parts of apps on every page; the menus and icons of Files even on the sign-in, through one import in `app.tsx`; a second copy of half the store beside the store.
- **The check:** the build weighs the first visit of all 40 pages in both languages and fails above the limit (300; sign-in pages 205; app page 385). Seen red on two pages. **It counts what a page needs to be drawn.** (*) What comes after that is not in it: the command window (10 KB, every page), uploads (4 KB, Files). With these Files has 315.
- The page of an app stays above 300: it is the host of apps itself. The old script `sizes` is gone, the check replaces it.
- **Ran:** 1765 unit tests; main interface 156 in Chromium and in Firefox; app pages 143 in Chromium, 142 and 1 skipped in Firefox and in WebKit; types, ESLint, verify 28/28. A first run had `paging.spec` red once ("only the rows in view are drawn") while I was compiling beside it; green in five runs since, cause not looked for.
- **Not run:** the suites on the merge with 29f29c2f8, server tests (nothing in Rust is changed), a real phone or a real network.

**Next:** 2 is written and measured once: sandbox and bundle earlier gain about 200 ms until the code of the app starts. The editor beside them does not: it blocks the page in the same moment and is 121 KB for apps that do not show it at first, so I leave that out. Then 8, 9, 7, 4.

## 00. The kit is through: **bbf38ba4 can go to main**

| Suite | 47e947db, whole | bbf38ba4 |
| --- | --- | --- |
| Main interface, Chromium and Firefox | 150 and 150 passed | `elements`: 42 and 42 passed |
| App pages, Chromium, Firefox, WebKit | 143; 142 and 1 skipped; 142 and 1 skipped | `parts`, `quality`, `long`: 16 each |
| `elements` in WebKit | 34 passed, 2 red | 42 passed, six runs of six that began (see 1) |

1. **The two red ones in WebKit** (text holds its place) were the test waiting for itself: the chunk was held until `goto` came back, and `goto` waited for the chunk. You mended that already (`commit`); 60 of 60 repeats are green. Some of my repeats never began a spec, because the page server of the run before was still closing.
2. **The jump is gone:** what stands below a late calendar stays at 974 px in all three browsers, it was 682 to 974. I did not measure main for it.
3. **Left over, also on main, does not hold the kit:** the day columns of week and day fail `label-content-name-mismatch` (the cell says "Tuesday, …, 1 entries", the entries in it show other words; `DayColumns.tsx`). Your new test looks only at the entries. And English says "1 entries" (`plugin.calendar.cell`).
4. **Not run:** the whole suites on bbf38ba4, as you ordered; Chat itself, which is not in this repository (a stand-in of mine behaves in three browsers); a real phone.
5. On 7df22203 `calendar has no findings` was red in the month view, mended since. `earlier-edition` and `surface-sign-in` were red on main since bd193058, mended in ecab25e2. My "140 passed" on c791971b hid that: the suite had built its packages from an older checkout.

## 01. sso: the server tests ran, both steps are ready

**Take eb5dae44**: 67ae1ed8 (step 1), b3bef482 (step 2) and main d0a4411f merged; only the licence file and this status collided. The same tests again on it: 215 passed, 0 failed, 20 ignored; clippy of the whole workspace clean. Before the merge, by name (sso, oidc, outbound, discovery, redirect, hardening, ai, store, registry, provider, upload, s3, mail, sign_in, idle, broken, chunk): **220 passed, 0 failed, 20 ignored** (Keycloak and others marked so). `crates/sso`: 10 passed, 3 need Keycloak. Clippy clean, `verify` 27 of 28: `boundaries` waits for your rows (`crates/sso`: `base`, `outbound`, `people`; `server` also `sso`). Not run: the whole server suite, a real provider.

## 1. For main: 92ec44ac (b67fa395 with bc0d820d merged), an upload that only trickles

It was simple. A body that sends less than 1 KB a second over twice `SERVER_IDLE_TIMEOUT` (150 seconds) is ended with 408 and gives its place back. Only the time in which the server waits for bytes counts, so a slow disk or S3 of ours ends nobody. It raises the price of holding places, it does not make it impossible: who sends 1 KB a second still keeps one.

| Ran on 92ec44ac | Result |
| --- | --- |
| `a_body_that_only_trickles_is_ended`, seen red first; `a_body_on_a_slow_line_arrives_whole` | green |
| Server tests by name: idle, stall, uploads, S3, mail, sign-in, chunks, single sign-on, redirects | 109 passed, 19 ignored |
| Clippy of the server; `verify` | clean; 28 of 28 |

**Not run:** the whole suites, browsers, IPv6 tests, a real S3.

## 2. The weight of the pages (findings, nothing changed)

Optimised server of cf6524aa, Chromium, processor four times slower, "Fast 4G" (165 ms, 8.1 Mbit/s), median of 5. KB as sent. First visit / second visit. "Seen" is the largest piece of content. "Work" is the main thread in all, "blocked" the part in tasks over 50 ms.

| Page | Requests | KB | JS KB | Seen ms | Usable ms | Work ms | Blocked ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Start | 38 / 10 | 498 / 17 | 411 / 0 | 1660 / 928 | 1689 / 805 | 730 / 695 | 181 / 179 |
| Files | 30 / 3 | 502 / 7 | 429 / 0 | 1616 / 900 | 1796 / 1068 | 1023 / 894 | 431 / 392 |
| Folder of 1,200 (*) | 30 / 3 | 507 / 12 | 429 / 0 | 1696 / 1064 | 1934 / 1282 | 1135 / 1113 | 529 / 574 |
| Settings | 31 / 3 | 489 / 7 | 418 / 0 | 1524 / 868 | 1770 / 913 | 883 / 820 | 346 / 324 |
| App Store | 32 / 3 | 504 / 7 | 430 / 0 | 1420 / 760 | 1716 / 804 | 757 / 715 | 232 / 222 |
| App page (**) | 36 / 6 | 680 / 11 | 598 / 0 | 1396 / 740 | 2740 / 1618 | 1050 / 877 | 263 / 224 |
| Sign-in | 24 / 1 | 446 / 3 | 378 / 0 | 1328 / 732 | 1665 / 773 | 639 / 590 | 213 / 212 |

(*) Before the mend of a941; measured again once that is on main. (**) Our probe app, which uses every part, so also the text editor. An app without `RichText` does not load that.

**No page keeps the limit of 300 KB of JavaScript.** Of the script loaded, 30 to 38% runs. The rest of a first visit: font 48 KB, CSS 16 KB.

Script by package on Files, KB: react-dom 54, `remote/host` (parts of apps) 40, Inertia 30, `features/files` 22, lucide 21, `features/shell` 16, English texts 14, `ui/kit` 12, `tanstack/virtual-core` 11, `ui/ribbon` 11, `@a-cloud/ui` 10, tailwind-merge 9, sonner 6, es-toolkit 6. The sign-in has nearly the same list, without the files and the shell. The app page adds ProseMirror and our editor, 127 in one piece.

Largest pieces, KB, with the part of them that runs:

| Piece | KB | Runs | Pulled in by | Not needed on |
| --- | --- | --- | --- | --- |
| `app` | 142 | 15 to 22% | `app.tsx` takes `WindowHost` and `signInEnded`, `SuiteLayout` the navigation and windows of apps: together all parts of apps, ribbon, board, table | every page but apps |
| `RichText` | 127 | 10% | `richtext.tsx`, only if the app names it | apps that only show text |
| react | 57 | 29 to 35% | all | - |
| inertia | 39 | 23 to 35% | all; precognition 3 of it | - |
| `FilesBrowser` | 21 | 51% | Files | - |
| `light` of the store | 19 | 28% | store: servers, keys and settings of apps at once | the store of a normal user |
| `dist` (Radix, floating-ui) | 17 | 23% | every menu | sign-in |
| `PageMain` | 15 | 60% | the shell | - |
| `pluginIcons` | 14 | 92% | a table of all icons for apps | sign-in |
| texts | 14 | 100% | all texts of the interface at once | most of it on each page |

Ranked by gain. "Tried" means built in a copy and weighed, so the number is measured, not guessed:

| # | What | Gain | How sure |
| --- | --- | --- | --- |
| 1 | Load the parts of apps only when an app or one of its windows is open | Files 429 to 352 KB, start 411 to 306, Settings 418 to 316, store 430 to 334, **sign-in 378 to 215**. Sign-in usable 1656 to 1242 ms. Blocked 25 to 55% less on both visits | tried, two runs of 4 rounds each, in turns with today's build. In Settings and the store the largest content came about 170 and 220 ms later, that needs a look |
| 2 | App page: start editor and sandbox page together with the bundle, today they come one after another | up to about 350 ms | read from the timeline |
| 3 | An editor for showing text only, apart from the one for writing | up to 100 KB on such apps | guess |
| 4 | Table (`virtual-core`) only from a length that needs it | 12 KB on Files | tried |
| 5 | Texts by area instead of all at once | about 8 KB | guess |
| 6 | tailwind-merge replaced by classes that do not collide | 7 to 8 KB | tried; much work |
| 7 | Precognition only where a form uses it | 3 KB | tried |
| 8 | Start page: pictures under "Continue" without `v`, so the browser asks for all of them on every visit; with it they are kept for a year, as in Files | 4 requests | read in the source |
| 9 | `favicon.svg` and `store-icon.svg` have no `Cache-Control` | 2 requests | read |

- **A trap in 1:** only making these imports lazy makes it worse (start 411 to 468 KB), because both pieces are asked for at start anyway. The condition is what gains. The sessions of `signInEnded` need a small register apart from `session.ts`.
- **After 1,** start 306, Settings 316, store 334 and Files 352 are still above 300. The rest must come from 4 to 7 and from the shell.
- **Preloading the font** gave no gain in one run.
- **Asked twice or late:** every page asks for its own address a second time (deferred: news and badges, 1.8 KB), the start page once more with `tz`. The search palette (11 to 16 KB) comes after the start, on purpose.
- **Limits of this measurement:** the server speaks HTTP/1.1 here, six connections; behind a proxy with HTTP/2 the many small files cost less. Times differ by up to 15% between runs, bytes do not. No real phone, no Firefox, no WebKit.

**Question:** do I build number 1, with 8 and 9? Without an answer I leave it and go on with `sso`.

## 3. `sso`, the page before any code moves

**In one sentence:** `crates/sso` gets the protocol (what is in `server/src/identity/oidc`, 1,109 lines); accounts, links and tables stay in `people`.

**Public functions and their callers**

| Function of `Oidc` | Caller |
| --- | --- |
| `new(Policy)` | `server/src/identity/mod.rs` |
| `begin(provider, redirect_uri, link_user)` gives the address and `Pending` | `sso_logins`, `sso_links` |
| `complete(pending, provider, secret, query)` gives `Completed` | `sso_logins` |
| `verify_logout_token(provider, token)` | `sso_backchannel` |
| `end_session_url(provider, hint, return_to)` | `sessions` |
| `check_issuer`, `discover_issuer` | `admin_sso` |

- `map_claims` becomes `Completed::claims_for(provider)`, so no caller handles raw claims. `OidcError` stays with its codes.
- `verify_with`, `Rules`, `TokenError`, `with_key_cooldown` are used outside only by tests. The tests move with the code, so these become private or a `testing` feature. `verify_token` and `parse_quota` have no caller outside and become private.

**Tables:** none. `oidc_providers`, `identities` and `sso_memberships` stay with `people`: the first sign-in writes the account, its link and its groups in one transaction, and `users`, `groups` and `group_members` belong to `people`. Moving them would need a second writer or a split transaction.

**Stays in the server:** routes and handlers, session and cookies, `steps` (what is pending between two requests), `vault` (sealed secret and ID token), second factor, audit, the rate limits.

**Depends on:** `base` (random tokens, time), `people` (`Provider`, `SsoClaims`), `outbound`; and `jsonwebtoken`, `sha2`, `subtle`, `base64`, `url`, `serde`, which are all in the lock file. `reqwest` with its feature `form` for the token request, no new crate.

**The framework's client goes.** `policy.client` does all it does here: no redirects, no proxy, checked addresses, 10 and 5 seconds. Its body is read in pieces with the same bound of 1 MB. So `ssrf.rs` goes with its line in `dialers.rs`. Its two other users, `ai` and the client of the store, take `Policy::public()` or `chosen_by_an_administrator()` directly.

**Steps:** 1. `ssrf.rs` away, all on `policy.client`, in place. 2. The move, with its tests (`sso/tokens`, `sso/tokens_real`, `hardening/discovery`). 3. Rows for `crates/sso` in `AGENTS.md` and `xtask`: **yours**, I write the wish here. Until then `boundaries` is red.

**Questions, with what I do without an answer:** tables stay in `people` (yes). `Oidc` keeps its name (yes). I begin with step 1 only after your word.

Still waiting for your word from before: `pg_trgm` for parts of words.
