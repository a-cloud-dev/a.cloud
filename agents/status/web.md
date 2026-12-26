# web: state of the work

Order of 26 December, 09:15 UTC: the interface in clean parts. Branch `platform2/web-parts`, cut from f966e68f. The state before it is in this file at f966e68f.

**1. happy-dom 21:** done, all 1,567 web tests with it.

**2a. Page:** done.
- **One now:** `app.tsx` draws a page in `SuiteLayout` (33 pages set it by hand); `Page` names the browser tab after its title, `tab` where the tab says something else (53 files drew a `<Head>`, 6 do now: four screens without `Page`, the plugin shell, the layout with the icon). 32 pages are one line that names the file of the view.
- **Better than the plan:** the lazy views of admin, account and plugins are gone too. A page is its own chunk already; behind it the view was loaded in a second step, with a placeholder in between. Now the server names the view and the layout in the page. The words of the tab are the same; in German and English.
- **Held by:** ESLint: no `Head` beside `Page`, no `SuiteLayout` in a page. `eslint.config.js` was over its limit and is three files now.
- **Lines:** 667 out, 132 in, of the code of this step alone (without the split of the ESLint file).
- **Bytes, gzip, everything a first visit needs:** System health 468 to 444 KB, sign-in 439 to 415, shared link 437 to 414, a folder 464 to 468.
- **Ran:** tsc, eslint, the web tests (the full run had 7 failures in mocks of the tests; mended, and 940 tests of the folders concerned run again, not all), 19 server tests of pages and headers, Chromium: 25 of the main suite, 63 of the plugin suite. Verify 18 of 18 and one with skipped parts.
- **Did not run:** Firefox, the rest of both browser suites, the rest of the server suite. They come once at the end.

**2b. `ui` owns its texts:** done.
- **One now:** a component of `ui` says its own words. 40 text props are gone from 24 components (`cancelLabel`, `closeLabel`, `copyLabel`, `clearLabel`, `todayLabel` and so on), and the language as a prop from five. A dialog with a cross says `cross="close"` or `cross="cancel"`. Props stay for a word that differs from place to place.
- **Gone with it:** `ZoneGate` and `useAccess` (drawn nowhere, only in their own test; the feature map named them), the list of child pages in the editor that no caller could reach, eleven unused or doubled texts per language.
- **Plan wrong:** `ScheduleTextContext` holds time zone and format, no words. It stays.
- **Held by:** ESLint refuses a `...Label` prop in `ui` that is not `confirm`, `copied`, `open`, `save` or `hide`; four tests.
- **Lines:** 465 out, 271 in, tests and checks included.
- **Ran:** tsc, eslint, build, all 1,574 web tests (two expected words the test itself had handed in; mended, those files run again), verify 19 of 19. The licence file had an old mark since happy-dom 21; made anew.
- **Did not run:** browser and server suites.

**Next:** 2c, form, dialog, list with paging, call with an error.

**Requests to the server:** none yet. **Questions:** none.
