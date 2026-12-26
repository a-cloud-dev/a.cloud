# web: state of the work

Order of 26 December for 0.7, branch `platform2/release-docs`, cut from 7ac6fe5c. The state before it is in this file at 7ac6fe5c.

**1. Firefox: cause found, not mended.** 3,000 entries, 300 rows a second, no graphics card, median / slowest 5 % of frames: 17 / 27 ms; rows with text only 17 / 18; without checkbox, share button and menu 17 / 19; at the speed of a wheel about 17 / 22. Five whole rows are drawn per frame, and their controls cost it; before, all rows were in the page from the start. Drawn later (`useDeferredValue`) 25. Only leaving the controls away while scrolling helps, and people would see that: left as it is.
**2. Ctrl+F or Cmd+F: 1344b43f.** The list could filter by type, people and time, not by name. New: a field in the filter bar, answered by the server for the whole folder, also what is not loaded. A second press is left to the browser; dialogs and editors keep theirs. Red seen for the server test. Found on the way and mended: a filter without hits took the filter bar away; on a phone "Clear filters" lay over the list. On a phone the field is hidden and the key does nothing new. Two words are new on the screen: "Filter by name" and the line in the list of keys.
**3. Installing: 5935051e.** `docs/install.md` is the one page, README is short and leads to it, its picture is of today. Gone: 0.5.1, `MAIL_HOSTNAME`, the images under `henryschwerdt`, the film, the demo, all links to the public pages. A test holds files and settings of the page against `deploy` (`server/tests/deploy.rs`).
**Mended in `deploy/docker-compose.enterprise.yml`,** red seen for both: it trusted whole private networks as proxies; two services with one port each were to start twice, the second one cannot.
**4. Notes for 0.7:** `docs/releases/0.7.md`.
