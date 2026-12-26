# web: state of the work

Orders of 26 December, 04:25 and 05:00 UTC, all of it done. Branch `platform2/release-faults`, cut from ec3cefae. The state before it is in this file at ec3cefae.

**A. Zip, `platform2/zip-limit` e7921aff.** Red seen. Its 10 archive tests, clippy and 1,518 web tests pass; verify 17 of 18: `boundaries` fails the same on 5464d838. Not run there: whole server suite, browser suites.
**B1. Store: 4a29fdfa.** What this server cannot run is not offered; an installed app that no longer fits says that it needs an update; an empty store says "There are no apps for your a.cloud yet". Three server tests seen red. Limit: the index does not name the lowest version of a.cloud or the interfaces a package needs. Such a package is still offered and refused only when installing, with a technical sentence.
**B2. Signed out: 11e5bb4f.** A notice says so, "Sign in" opens a new tab, page and typed text stay. Server test seen red; its browser tests were not run against the old code.
**B3. Audit: eef9513d.** Refused forms are recorded as failed. Red seen. Old entries stay as they are.
**5. Lost click: ecf71342.** The cause was not the late code: the answer to the rename closed whatever dialog was open by then. An answer now closes only its own dialog, everywhere. Three browser tests seen red. Limit: a refused rename whose field another dialog has replaced goes back to the old name without a word.
**B4. Letters on their way: d3987961.** Mended: when a page ends they are also kept in the tab, five minutes, for the same person and the same text, and taken back once. Red seen in browser and unit test. If the tab is closed instead of loaded again, they are still lost in this gap.
**`serve --roles`: bdc59abe.** It was one place. Red seen.
**Notes for 0.7:** three lines added (store, signed out, audit). The sentences about `2g` are untouched.

**Final run at bdc59abe:** server 1,795 passed, 0 failed, 41 ignored; web 1,567; tsc, eslint, fmt, clippy clean; verify 19 of 19.
Main suite: 138 passed, 1 failed in each browser. Both were faults of my new tests: one took "Installed" for "Install", one did not expect the question for the password after a long run. Corrected; the three files concerned pass in both browsers (9 and 9). The whole main suite was not run again after that.
Plugin suite: Chromium 143 passed; Firefox 141 passed, 1 skipped, **1 failed**, see the finding.

**Finding, not mended:** in Firefox an app that floods its page with messages sometimes crashes the tab instead of ending in the error card (`pages.spec.ts:78`). Alone, repeated: 4 of 30 here, 1 of 40 at ec3cefae, so it is older than this branch; whether it became more frequent these numbers do not say. Cause not found.
**Question:** 1. Shall I look for the cause of that crash? If nobody answers: no, `platform2/s3-complete` comes first.
