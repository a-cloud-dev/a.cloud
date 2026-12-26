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

**Next:** 2e, `drag.ts`, the test with a finger first.

**Requests to the server** (each answers JSON today, as a form it would be a plain visit): `PUT /admin/search/settings`, `POST /admin/search/backfill`, `POST /admin/store/registries` and its `/sync`. Invitations, import, agents and app passwords stay as they are: their secret must not lie in the session.
