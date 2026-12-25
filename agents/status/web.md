# web: state of the work

Branch `platform2/web-next`, with `main` (344266da) and `platform2/round-95` (7e4923b1) in it. The final run on f6c02e80 is under way; numbers of runs below are of the states named.

**Done.** A `web-lean`, B `web-next` (8: d23c9de2, 4a: cd2d9fe7, 4b: 6e45d408), C `web-admin-forms` (854d0603), joined in 97bccd62. A: only the chosen language loads, together with the page; the texts of the administration only there (d9033c67); a visit for a part reads only that part (8783418d, red on `/admin/users`); the list says its whole length (524c3958); scrolling draws only new lines (red seen).
**The two orders.** eefedf8e is out, also its test: the one on `main` checks more. `clientVisit.ts` is out: with 9ae90a4c alone `files.spec.ts:209` passed 16 of 16 in Chromium and in Firefox at a load of 11. Its cases push and replace are in `pageComponents.dom.test.tsx`, both red without the mend. The case of "another page" tested the retry itself. On `main` the click was lost 13 times of 36.
**Not covered by the mend:** an address changed by code within the same task in which an answer is worked on, 1 to 4 microtasks after it. A click is a task of its own; moved step by step over 25 places it was never lost.

**Requests and KB, Chromium, `main` c57e72c3 → 9ae90a4c:** first visit of the sign-in 24 / 474 → 23 / 458; of the files 27 / 503 → 26 / 487; open a folder 2 / 4.8 → 1 / 3.0; back 2 / 4.4 → 1 / 2.6; starred 4 / 8.0 → 3 / 6.3; star a file 2 / 4.3 → 2 / 4.2; trash one 2 / 4.2 → 2 / 4.2; trash ten 20 / 41 → 2 / 4.0; security 4 / 14.2 → 3 / 12.4; groups 4 / 8.5 → 3 / 6.7; search results 27 / 14.0 → 26 / 12.4. More than before: people of the administration 32 / 31 → 31 / 44, its texts come once then. Firefox is the same within 1 KB per way.
**Lists, 1,200 | 10,000 entries, Chromium:** first rows 548 → 219 | 628 → 238 ms; all loaded 2.2 → 0.5 | 94 → 6.2 s; slowest 5 % of frames 38 → 20 | 204 → 19 ms; script memory 120 → 12 | 966 → 15 MB.
**Firefox:** first rows 772 → 423 | 750 → 404 ms; all loaded 3.5 → 1.1 s | not after 100 s (8,200) → 9.5 s; **slower:** frames while scrolling fast, median 17 → 24 | 17 → 19 ms, slowest 5 % 26 → 34 | 18 → 34 ms.
**Finding:** the browser's own search finds only rows that are drawn (about 28), before it found all that were loaded. Screen readers hear the length of the folder from the start (`aria-rowcount` 1,201, before 201); this was read from the page, no screen reader ran. The tiles say "unknown" until all are loaded.
**Lines** of `server/resources` without tests: 53,935 → 51,854.
