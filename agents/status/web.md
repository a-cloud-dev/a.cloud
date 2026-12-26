# web: state of the work

Order of 26 December, 10:15 UTC: two parts of the server. Branch `platform2/web-server-parts`, cut from d0c249bd. The state before it is in this file at d0c249bd.

**1. The audit trail:** done (a27f3fe7, 177071e9, f7be0bdc).
- Each changing route in `routes.toml` says what the trail keeps, or why nothing; 216 entries. The old list is gone. The check `trail` refuses a changing route without either.
- Before the old list went, a test compared its 82 rules and the 11 of the core with the new entries: the same words.
- **Two gaps found and mended, tests seen red:** 28 routes for team folders used by clients, and making and deleting the access of an agent, were not recorded. Four recorded actions had no sentence on the screen; added in both languages.
- **One difference:** a path that looks like a route of a client but is none (404) no longer leaves a row.

**2. `xtask`:** done (5ce91874). Each helper stands once, each check is one file. All 213 tests kept, 3 new, 216 pass. On a tree broken on purpose the old one finds 438 faults, the new one the same and one more.
- **Hole closed, red seen:** a workspace without `[workspace.lints]` passed the check for `unsafe` in silence.

**3. What was open and needs no server:** done (50bb5f61, 89aa6faf). 41 texts per language that nothing says are out, a test keeps it so; the cache with one user is out; clocks, waiting for a pause, and folding until it fits are one each; `store.ts` lies below `ui` and `http`, so the last sets of listeners by hand in `http` are gone. 115 lines in, 350 out.
- **Fault mended, red seen:** in "Delete account" a plan that could not be read took the dialog down, and a second opening showed the old numbers.

**`web-interfaces.md`**
- Done: dead parts, page and layout, settings form, dialog form, call with an error, editing in place, unused texts, own cache; `notifications` kept, `hello` ignored, poll only without the stream, page data lazy, shared props kept, one route for many files, password length, language from the document, folder fetched ahead with a delay.
- Wrong in the plan: hand-built tables into `DataTable`; one list with paging (one caller only).
- Open, needs the server: starred and trash in pages; choices of the dialogs in people and permissions only when a dialog opens.
- Open, a decision: the 12,364 lines only an app wants, the engine view, the built-in AI.

**`web-inside.md`**
- Done: steps 1 to 10. The last of step 7, the four pages of search and registries, came with 8c96a912.
- Wrong in the plan: `useEvenLeads` as subgrid (rows ask for their own width, and such a row cannot take part in a subgrid); `useRoomBeside` as container query (it chooses between two components and limits the dragging, CSS does neither); outside press by Radix (its three users are no Radix parts); `ScheduleTextContext` holds no words; leaving is one already; one `ui/index.ts` (it would pull everything into each page).
- Open, a decision: "phone" ends at 719 px in some places and at 767 in others. One number moves the layout between them, so I left it.

**Ran on 89aa6faf:** tsc, eslint, verify, web tests of `ui`, `remote` and eslint (1,251); all 1,666 web tests on 50bb5f61, one line before it.
Browser suites on 89aa6faf: main 140 in Chromium and 140 in Firefox, plugins 143 in Chromium, 142 in Firefox with 1 skipped; none failed. The first start in Firefox failed on the preview server still closing, started again.
Server: clippy with `-D warnings` for `api`, `server` and `xtask`; 296 tests of `api`, 42 of the server (trail, security, team folders, agents), 216 of `xtask`.
The measuring test of going back, red on `main` d4ea27f6 in both browsers, was a fault of the test; 4bd481e5 has mended it, green here.
**Joined with 8c96a912:** tsc, eslint, verify 23 of 23, clippy, all web tests: 1,666 passed and 2 failed, red in 8c96a912 already. They still answered JSON where the pages send forms now; mended, that folder is green. The browser suites and server tests above ran before this merge.
**Did not run:** the whole server suite and the crates since d0c249bd, WebKit.

**Requests to the server:** the two open lines above. **Questions:** 719 or 767 px? Taken until answered: both stay.
