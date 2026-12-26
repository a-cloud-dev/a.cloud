# web: state of the work

Order of 26 December, 09:15 UTC: the interface in clean parts. Branch `platform2/web-parts`, cut from f966e68f. The state before it is in this file at f966e68f.

**1, 2a, 2b:** done (6e4a29f5, 98585cd4, 7b9642b8), told in this file at 7b9642b8. `main` d4ea27f6 merged (d14b5ab8): tsc, eslint, verify, all 1,615 web tests (two failed in a mock, mended, that folder run again).

**2c. Form, dialog, list, request with an error:** done, four commits (8af10bb2, 76b22074, 743f0ded and the one with this text).
- **Dialogs, one now:** `Dialog` and `Drawer` take `onClose`; Cancel and the one button come from `confirm`. Fields in a dialog are `FormDialog`: the rule, the app server and the team folder had their own forms.
- **Requests, one now:** `useRequest` (answer, error, busy; the newest counts) in place of `useAsk` and a state by hand in each: invitation, import, search settings, backfill, app passwords, agents, permission questions, pictures, passkeys.
- **Settings, one now:** `useSettingsForm` for server settings, AI, profile, three network cards, settings of an app. Password, first setup, app keys and the sign-in provider keep `useForm`: they hold a secret or have steps.
- **Lists with paging: nothing built.** Only the users list pages back and forth; audit, search and files go on by cursor. A shared piece would have one caller.
- **Three faults mended:** a refused name of a team folder said nothing (test seen red); who closed "Confirm it is you" left the button dead (seen red); and starting the second factor told no error (no test of its own).
- **What a person can notice besides:** in the dialog for a rule, an error without a field stands above the buttons, as in every dialog, no longer at the top. The note of a failed passkey goes away while it is tried again.
- **Held by ESLint:** no form in a `Dialog`, no `failureText` and no `useForm` in a feature; the exceptions are named in `eslint.config.js`.
- **Lines, tests and checks included:** 794 out, 929 in; most of what came in is tests.
- **Ran:** tsc, eslint, verify (22 passed, one with skipped parts), the web tests of the folders concerned after each commit; new tests ran on the old code too, where it was not a fault they pass on both.
- **Did not run:** browser suites, server suite, all web tests together since the merge. They come once at the end. The passkey at the second step of sign-in and the picture of a profile have no web test of their own.

**Next:** 2d, one suggestion menu and the commands of RichText, then focus, keys and leaving.

**Requests to the server** (each answers JSON today, as a form it would be a plain visit): `PUT /admin/search/settings`, `POST /admin/search/backfill`, `POST /admin/store/registries` and its `/sync`. Invitations, import, agents and app passwords stay as they are: their secret must not lie in the session.

**Question:** the card for own app keys of `main` says "Copy public half" and "Copying did not work" where everything else says the common words, so `CopyField` has two props for one caller. May it say the common words? Without an answer it stays.
