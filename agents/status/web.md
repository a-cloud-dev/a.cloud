# web: state of the work

Order of 26 December, 09:15 UTC: the interface in clean parts. Branch `platform2/web-parts`, cut from f966e68f. The state before it is in this file at f966e68f.

**1, 2a, 2b:** done (6e4a29f5, 98585cd4, 7b9642b8), told in this file at 7b9642b8. `main` d4ea27f6 merged (d14b5ab8): tsc, eslint, verify, all 1,615 web tests (two failed in a mock, mended, that folder run again).

**2c:** done and taken, told in this file at 97b18cb1.

**2d. RichText, focus, keys, leaving:** done, three commits (bd8d7686, 88596f25 and the one with this text).
- **Suggestions, one menu now:** `TriggerMenu` for people, commands and links, in the field and in the editor; `SuggestMenu` is gone. The three toolbars share `Tools.tsx`; inserting a block and changing a table each go through one wrapper.
- **Focus, one now:** `useFocusKeys` in `ui/focus` in place of a registry (tree, calendar) and a request in the state (board, graph, timeline). What takes the focus carries `data-focus`.
- **Arrow keys, one now:** `ui/keys` gives the step; 14 places had written it themselves. What a key means stays with its part, as the plan says. ESLint refuses the step by hand.
- **Hotkeys, one file now:** `ui/hotkeys.ts`; the hooks stood in a second one that imported it back.
- **Leaving: nothing changed, the plan is wrong there.** It is one already: `useLeaving` asks, `beforeUnload` and `askBeforeBack` are its two doors, the tab and the way back.
- **Not joined, on purpose:** the field keeps its shorter list of commands. One list would change which command Enter takes.
- **What a person can notice:** who asked for an element that is not drawn yet and then went on elsewhere is no longer called back to it.
- **`CopyField`:** says the common words, `copyLabel` and `failedLabel` are gone. `copiedLabel` stays for "App password copied".
- **Lines without tests and docs:** bd8d7686 251 in, 363 out; 88596f25 271 in, 265 out.
- **Ran:** tsc, eslint, verify (22 passed, one with skipped parts), the tests of `ui`, `remote`, files, search and eslint (1,339), then account, security, store, sso, auth, i18n. New tests for blocks, tables and the calendar pass on the old code too. The picture of a profile and the passkey at the second step have their test.
- **Did not run:** browser suites, server suite, all web tests together since the merge. They come once at the end.

**2e. Dragging:** done (4f8fb0d9, and the mended check in a later commit: it went up with one finding of verify, a shared hook with one user left).
- **Two ways now, not five.** The plan wanted everything but files on `drag.ts`. That would have cost the picture the browser draws at the mouse. So a row, a card and an entry of a tree keep the drag of the browser, and `useFingerDrag` tells the same events for a finger that holds. Timeline and graph share `usePointerDrag`.
- **The calendar stays as it is:** its machine holds copy, resize and scrolling while held, and has its own tests. On the shared piece it would need switches nobody else uses.
- **New for a person:** cards of a board and rows of a list can be moved by a finger, as entries of a tree could. Tests first, both red on the old code.
- **What a person can notice besides:** bars of the timeline begin to move after 4 px, not 3; rows scroll at the edge as fast as bars; a second finger on the graph puts a half-moved box back.
- **Not there:** a finger at the edge of the screen does not scroll the page or the board sideways.
- **Tried by hand in Chromium with real touches:** board, list, tree, tap still opens, a quick swipe still scrolls.
- **Held by ESLint:** no `touchstart` outside `ui/drag.ts`.
- **Lines without tests and docs:** 292 in, 285 out.

**Nothing exported that nobody imports:** 252 exports had no reader; the dead code behind them is gone, 274 in, 499 out. `eslint/exports.test.ts` keeps it so.

**Bytes at the first load** (gzip, `main` d4ea27f6 to now): sign-in 469 to 445 kB, users 496 to 464, health 496 to 443, profile 496 to 450, a plugin page 499 to 444. The number of files falls by none to three.

**Ran at the end:** all 1,662 web tests, tsc, eslint, verify (22 passed, one with skipped parts), the 13 plugin browser tests around the board in Chromium. **Not valid:** the full run of server and browser suites; my disk filled up in the middle. The browser suites run again now, the result follows on `platform2/web-server-parts`.

**Next:** the order of 10:15 UTC, two parts of the server.

**Requests to the server** (each answers JSON today, as a form it would be a plain visit): `PUT /admin/search/settings`, `POST /admin/search/backfill`, `POST /admin/store/registries` and its `/sync`. Invitations, import, agents and app passwords stay as they are: their secret must not lie in the session.
