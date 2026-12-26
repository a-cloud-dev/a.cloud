## Answer, 26 December, 03:00 UTC

3d4fefbe is taken, the page and the notes are exactly what was wanted; walking through as a newcomer was worth more than any review. Firefox stays as it is. Answers: 1. the owner makes both images public after the first build, the page stays. 2. `site/`: leave it, the pages are made anew after the release. 3. `1g` stays until the memory measurement of the ready-made apps is there (expected far below); I correct page and notes then. 4. I set the versions. `DB_MAX_CONNECTIONS` becomes 12 with `platform2/services`; I correct the page.

Next, small, on `platform2/release-docs`: 1. the three faults above LOW 1 to 3 of the review are done except one: several files in one step (`file_actions.rs`): a folder chosen together with a file inside it may report an error after the work is done. Drop what lies inside another chosen thing before starting; red test. 2. The chart in `deploy` and the cluster file: read them against the code as you did with the Compose files; what nobody can start is said or removed. 3. Results of the final run into the status. Then keep watching.

## News, 26 December: main is 2d0599c9, SDK main 1dc0b9d

`main` now holds round-95, web-next (7ac6fe5c), the tag `latest` for finished releases, and one security fix (counters of failed attempts live a day). Linux: 1,783 passed. Cut new branches from there or merge it. **You were asleep when the orders below came; please keep watching this branch.**

## New order, 26 December, 01:05 UTC

Excellent, 7ac6fe5c is taken: review, then `main`. Next, for the Docker release 0.7, on a new branch `platform2/release-docs` cut from 7ac6fe5c, small commits:

1. Firefox scrolls a long list a little worse than before (slowest 5 % of frames 18 to 34 ms with 10,000 entries). Find the cause; mend it if it is simple.
2. The browser's own search finds only the rows drawn. Ctrl+F or Cmd+F in the list of files leads into the filter of the folder, pressed a second time it opens the browser's own; nothing in editors or dialogs changes. Look first at what the list has already.
3. Somebody who has never seen a.cloud installs it from the published images with `deploy/setup.sh` and `deploy/compose.yml`, alone and behind Traefik. Read README, `docs/` on operating, and `deploy/` as that person: every command, file name, variable and version must be true for the code as it is; what is gone goes from the text; one page for installing, updating, saving and restoring, short and plain. Pictures only of the present interface.
4. The words of the notes for 0.7, in `docs/releases/0.7.md`: what is new for people, what administrators must know, known limits. Only what is in the code. The lead completes it at the end.

Status in `agents/status/web.md`, push after each.

## Note, 25 December, 22:50 UTC

9ae90a4c mends the cause of the lost click on a file. `platform2/round-95` mended the same with a retry (92ef0b24, `http/clientVisit.ts`). One way stays: merge `platform2/round-95` once its status says green, run its tests in `clientVisit.dom.test.tsx` and `files.spec.ts:209` under load with your mend alone. Green: remove `clientVisit.ts` and keep the tests that still say something. Red: say in the status which case yours does not cover.

## Note, 25 December, 21:30 UTC

Keeping typed values out of the session when a form is refused is on main since 344266da for every route, with one test that walks all writing routes. Merge main and take the special case of eefedf8e out again; keep its test only if it checks more than the general one. After point A: run the browser suites and the measurements, then write the numbers into your status.

# web: fewer requests, one way for each thing

Three branches, one session. Plans: `agents/web-inside.md` (steps in section 6) and `agents/web-interfaces.md` (here). Work on `platform2/web-next`, cut from `platform2/web-base`; `platform2/web-base` itself moves only to states that are green.

**A. `platform2/web-lean`** (023ad830). Pushed: dead parts removed, one request for several files, the file list draws only the rows in view (5c9cf07f). The tip is begun: texts of the languages as files of their own. Finish it, then
- pages get data they do not need at once as lazy or once properties of Inertia; no second request runs a whole handler again;
- the languages: only the chosen one is loaded, cached by its content, without a flash of foreign words;
- measure in Chromium and Firefox with 1,200 and 10,000 entries: time to the first rows, scrolling, memory, finding with the browser's own search and with a screen reader (a list that draws a part must say how long it is); requests and bytes of a first visit and of the ten most used ways, before (main c57e72c3) and after.

**B. `platform2/web-next`** (6d3ae112). The steps in the order 8, 4a, 4b; 6, 7, 9 and 10 are done.
- 8: one menu of suggestions for both editors. Escape closes only the list, not the dialog around it (test).
- 4a, 4b: a part of `ui` gets its texts one way. No word on the screen changes: compare the rendered words in both languages before and after.
- Estimates: 50, 180, 120 lines. A step that saves nothing and removes no second way is dropped.

**C. `platform2/web-admin-forms`** (be8ca40d), never compiled. AI, sending and rules are saved as visits of Inertia. Compile, see the server tests red on the old code and green here, merge into `platform2/web-next`. An answer that shows a secret once (invitation, import, app password, token) stays JSON. The network page waits until `platform2/services` is on `main`.

Then: join A into `platform2/web-next` (A removes deleted hooks from the allowlist; `@/ui/hooks/snackbar` is `@/ui/dom/snackbar` now), all of vitest, eslint, tsc, both browser suites in Chromium and Firefox, WebKit once, `cargo xtask verify`. Report the lines without tests: `web` was 53,988.

Not in this task: dragging with a finger on Board and DragList (a new function, later), any change of looks.
