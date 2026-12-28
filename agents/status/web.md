# web: state of the work

Branches `platform2/kit-apps` and `sdk/kit-apps`, 28 December, with main a8210c747 and SDK main 70752a4. Newest on top. (`platform2/assistant` and `platform2/page-weight` are done.)

## Part 14, `page` and `onPage` on `List`, **kit 0.139.0, level 135**: **d38a8c572**, SDK **5e4cb3e**

- **With this 11 to 14 are all handed over, table A is done as far as it was ordered (15 to 17 of the list were not in the order). Question: what comes next?** Until somebody says so I change nothing in the kit.
- As on a `Table`: `page={{ from, to, total }}` puts "21–40 of 45" and two arrows below the list, `onPage` gets `previous` or `next`. Works with lists that are chosen from and sorted too; what was chosen stays chosen. Contacts and Projects can take out their pagers. The words are those the table has, no new ones.
- `ui/Paging` is the part, once for both; the look of the table did not change. A list without `page` is drawn exactly as before.
- **Weight:** `plugins/View` 340.0 of 360, Files 298.1 of 300.
- **Ran:** whole suites in Chromium, main **182 of 182** (with it the mend 891079df3 for the App Store below), app pages **380 of 380**; the new tests and `register` in three browsers 24 of 24; web 2,152, SDK 444, `verify` 27 of 27. New tests, no old code to be red. **Did not run:** Firefox and WebKit whole, Rust tests, a real app. main ad213e533 was merged after these runs. **Do not take 12224f511 by itself:** I pushed it with an unresolved conflict in `server/scripts/real-server.ts`; the commit after it takes the file as main has it.

## Part 13, `<Surface height="content" most={600}>`, **kit 0.138.0, level 134**: **3e8564992**, SDK **5cb6632**

- The frame is as high as what the surface draws, follows it both ways, and stops at `most` (4,000 if nothing is said); then it scrolls inside. Mail (three times) and Projects (once) can take out their measuring. A surface that says nothing or a number is as before.
- For the agents of the apps: it counts the `body` with its padding. Nothing in it may be as high as the frame (`100vh`) or lie outside the flow. It is in the guide.
- **Weight:** `plugins/View` 339.6 of 360, Files 298.2 of 300 as before. One line in the list ESLint leaves out, `surface/fit.js` beside its neighbours `hold.js` and `scroll.js`.
- **Found after merging main, mended in the tests: 891079df3; main has mended the same itself since, nothing to take.** Since b6608fba5 every new server reads the real App Store at its start, and so did the servers of the browser tests: two tests were red (`admin.spec` "a store without an app", `app-settings.spec`), and they depended on the internet. `scripts/real-server.ts` now says `READ_APP_STORE=false`, as `binary_http` does.
- **Ran:** app pages in Chromium **377 of 377**; main **180 of 182**, the two above, green after the mend together with the other store tests (8 of 8); the whole main suite green with part 14; `grows` and the plain surface tests in three browsers 45 of 45; web 2,152, SDK 443, `verify` 27 of 27, the Rust tests of `plugin_surface`. New tests, no old code to be red. **Did not run:** Firefox and WebKit whole, other Rust tests, a real app.

## Part 12, `MomentPicker`, **kit 0.137.0, level 133**: **14877bdf3**, SDK **76af2ce**

- The number is mine, nobody answered; if it is taken, say so and I renumber.
- A button, with an icon or its words, opens the named moments, each with its day and time beside it, then "Day and time" for any other. `onChoose` gets the moment as `toISOString()` writes it, always one still to come, by the clock of the device.
- Two things more than the list asked for, because the apps need them: **`open` and `onClose`** make it a dialog the page opens, as Mail does from the key B and Chat from the menu of a message; and a moment may be **`in: 20`** minutes from the press, else "in 20 minutes" is wrong on a page that stood open. What has passed is not shown.
- Words new on the screen: "Day and time", "Day", "Time", "Choose a time that is still to come", and in German.
- **Ran:** whole suites in Chromium, main **182 of 182**, app pages **374 of 374**; `when` in three browsers 12 of 12; web 2,151, SDK 443, `verify` 27 of 27. All tests are new, there was no old code to be red. **Did not run:** Firefox and WebKit whole, Rust tests, a real app.
- **Weight:** `plugins/View` 339.5 of 360 (it loads with its first use). Files **298.2 of 300**.
- **Seen, not changed:** in every `TimeField` the list of times stays open while somebody types and can cover the button below it; Enter or Tab closes it.

## Both suites in Firefox and WebKit, two faults mended; main with 0.8.0 merged in **cdbef7fdf**

- Part 11 (a8473fd8f, SDK b5cd252) is **not in main yet**.
- **Mended, c55ba04d5: a file dropped on Files in Safari could do nothing and say nothing.** When Safari finds no path on the disk for it, reading failed silently. The file itself is taken now; folders are walked as before. Seen with a file made in the page; whether a person meets it with a file of the Finder I cannot say, I have no Safari.
- **Mended, 28c7cf71b: `RichText` is called by its `label` for screen readers**, not "Text", also when read and when written together. No change of the kit. **Browser tests of apps that look for a text box named "Text" need its label now.**
- **On my branch with part 11 (main a8210c747):** Firefox main **182 of 182**, app pages **364, 6 skipped**. WebKit app pages **364, 6 skipped**. WebKit main, for the first time: **174 passed, 7 failed, 1 did not run**:
  - 2 the dropped files above, red on the old code and green now.
  - 3 tests too fast for WebKit (hours of a week twice, scrolling a long folder), mended in d912dc074; scrolling 24 of 24 in WebKit after it.
  - `plugin-page`: the style that Playwright adds for a screenshot is refused by our policy; without screenshots green. Not a fault, left.
  - `passkey`: Playwright's stand-in gives WebKit an answer that is no real one, so passkeys in Safari are **not proven**.
- The main suite has no WebKit project in the repository; I ran it with a file of my own. **Question: shall it get one, without those two?** I leave it as it is.
- **After merging 0.8.0, with a new server:** Chromium main **182 of 182**, app pages **370 of 370**, web 2,151, SDK 441 (its main merged in 9be6afa), `verify` 27 of 27. Texts and pasted files in three browsers 160 passed, 2 skipped, before the merge. **Did not run:** Firefox and WebKit after the merge, Rust tests, a real Safari, a real app.
- **Weight:** `plugins/View` 339.3 of 360, Files 298.0 of 300.

## Part 11, `MultiSelectField onCreate`, **kit 0.136.0, level 132**: **a8473fd8f**, SDK **b5cd252**; three tests of main mended in **a75134c0d**

- With `onCreate` a field above the options finds one by its name; a name that is not there is offered as "Create". Arrows and Enter without leaving the field, a long list keeps the marked entry in sight. A name that is there, however written, is not offered again. Without `onCreate` nothing changes.
- **Whole suites in Chromium with a new server, on main a8210c747:** main **180 of 182**, app pages **369 of 370**. The three red ones were tests behind main's new words, not faults: the arrow "Contracts öffnen" beside the folder, "Storage limit" without "in GB", and the page behind "Devices". Mended and green alone: `german-flows` and `quota` 5 of 5, `measure` 7 of 7. The whole suites were not run again for that.
- `labels` in three browsers 15 of 15, web 2,149, SDK 441, `verify` 27 of 27. **Red first:** the arrows in a long list; the rest had no old code. **Did not run:** Rust tests, a real app.
- **Weight:** `plugins/View` 339.4 of 360, Files 297.9 of 300.
- **Next:** no change of kit or host. Both whole suites in Firefox, the app pages in WebKit too (the main suite has no WebKit project), then the label of `RichText`.

## Order 58, **kit 0.135.0, level 131**: **39764be49**, SDK **18bd713**; both mains merged in **1e3b61e0e** and SDK **3def4c5**

- (a) **Pasted files.** One paste goes to one part: the one the person is in, else a `FileField` of the same form, else the `DropArea`, else the first `FileField`. In a dialog or window only what is in it; if nothing there takes files, nothing happens. Words stay words in a field, also when a picture comes with them (cells of a sheet). `FileField` refuses what `accept` does not name, only for pasted files. `RichText` takes them with `onUpload` and its own limits; it never took *dropped* files, that stays: they go to the `DropArea`.
- (b) **`signOnNarrow`** on a `chip`, `tag` or `avatar` of a `ListItem`: below 768 px of list width only icon, dot or face, with the name as tip and for screen readers. The width of the list decides, not whether a title is cut, so all rows agree. At 1024 px with the side bar the signs show, at 1440 the names. Aligned columns are measured again when the width changes; before they were not.
- (c) `Attachments` in a `Form` are as wide as the form. (d) A line, and an area with one day, draws a lone point 6 px wide.
- **Red on the old code:** seven of eight; "a dialog keeps a paste from the page behind" was green, nothing took a paste.
- **Ran before the merge:** main browser suite in Chromium **181 of 181**, all app-page suites in Chromium **365 of 365**, the six specs concerned in three browsers 145 passed, 2 skipped (their own rule: clipboard only in Chromium). **After it:** `report`, `epics`, `sprints`, `attached` in three browsers 69 of 69, web 2,149, SDK 439, `verify` 27 of 27. **Did not run:** the whole suites after the merge, Firefox and WebKit whole, Rust tests, a real Ctrl+V (the tests send the event), a real app.
- **Weight:** `plugins/View` 339.3 of 360. `files/Collection` **298.0 of 300** and `files/Folder` 297.9: 2 KB are left there, tight for the next one who touches Files.
- **Seen, not changed:** the text field of `RichText` is called "Text" for screen readers, its `label` is not used.

## Order 57 and `Attachments open`, **kit 0.134.0, level 130**: **d7576b7b0**, SDK **ec1e323**, both mains merged

- (a) **`Section`** with `onFold`, `open` and `short` (flat, as the kit names events, not an object `fold`): the whole title row is the button, 44 px for a finger; `actions` and `facts` stay beside it, closed too. (b) `Surface` from 20 px on.
- (c) **One counter.** With an unread number at the arrow back the sign of the app never has one, also not another number, and the number stands beside the arrow. Without a number at the arrow the sign keeps its own.
- (d) A surface with `height="fill"` has **`--foot-room`**, the pixels the round button covers and 8 more, `0px` where none is. The app puts `padding-bottom: var(--foot-room, 0px)` on what scrolls: **Mail has to add that line.** No listener of the surface is called for it; a test counts.
- **`Attachments open={id} onClose`**: the arrows inside go on and tell `onOpen`. Only files with a `picture` open there; clear `open` in `onClose`, else the same one does not open again.
- **Red on the old code:** the fold, its 44 px and cut line, the two counters, the counter on top of the arrow, the room below the last row; 20 px red in the SDK. `open` had no old code. A picture showed one more, then tested: a long `short` pushed "Start sprint" off a phone.
- **Ran:** main browser suite in Chromium with a new server **181 of 181**, all app-page suites in Chromium **358 of 358**, `sprints`, `head`, `attached` in three browsers 57 of 57, `outbox` in three before the counter moved, web 2,133, SDK 438, `verify` 27 of 27. **Did not run:** Firefox and WebKit whole, Rust tests (no Rust changed by me), a real phone, a real app.
- **Weight:** `plugins/View` 338.5 of 360 (338.0), `files/Folder` and `files/Collection` 297.5 of 300 (297.3).
- **Next:** 11 as kit 0.135.0, level 131, then 12 to 14.

## Part 6 `<Comment>` with **kit 0.132.0, level 128**, and order 56: **7989076ea**, **b9ba38c54**, **b9b157a90**; SDK **26803dc**

- **The table is a late part now**, fetched before the first picture of a page that has one: `plugins/View` **338.1 of 360 KB** with the comments in it (353.0 before), 21 KB are free.
- **`Comment`**: `author`, `avatar`, `at`, `edited`, `marks`, `quote`, `current`, `actions` with `onAction`; its children are any content, `Comment`s among them are answers, one step to the right and no further. Actions show under the pointer and with the keyboard, on a phone they are one menu. Guide "Comments" with an example that builds. **In the same kit:** the initials for surfaces (53c), and the guide says where Tab goes in a `DockWindow`.
- **56, no rule of ours, two causes, both in the test.** *Later press, seen in Chromium:* it never reaches the surface, it lands on the `IFRAME` element of the shell 6 to 12 ms after the dialog left the page. The browser sorts presses by the last picture it painted, and there the dialog still covers everything. Pressed 0 ms after Escape 24 of 30 are lost, at 16 ms 6, at 30 ms 1, at 60 ms none; after two painted frames **0 of 180** in three browsers. *First press, seen in Firefox:* this fixture asks for a menu by itself when it starts, and the shell gives a request 150 ms for its press to arrive; the first press of the test fell into it and opened that menu. The test waits for the picture and for that refusal: **120 of 120** in three browsers under load; with the first wait alone Firefox lost 3 of 16.
- **Ran:** main browser suite in Chromium **181 of 181** and all app-page suites in Chromium **349 of 349** before main 350ecf684 was merged; after it web 2,133, `remarks` 60 of 60, `head` 9 of 9 in three browsers, `verify` 28 of 28, SDK 434 at that commit. **Red first:** the edge of the quote; the rest of `Comment` had no old code to be red on. **Did not run:** Firefox and WebKit whole, Rust tests (no Rust changed), a real phone, an app that uses it.
- **Next:** 11, written and with SDK tests, not yet tried in a browser.

## Orders 53 and 52: **7efd573ed** and **93c29c7eb**, main 287c5c3d5 merged in **dae1a77f8**. No change of the kit

- **53** (a) The number at the way back stands wholly inside the bar. (b) `tabs="beside"` goes by the width of the head: beside a list at 800 and 1000 the name is whole, tabs without room are in "More", the chosen one always stands in the row. (c) Only letters and digits make initials, brackets do not count; "Ada O'Berg (Harbour)" is AO. **In surfaces (Chat's own rows) that comes with kit 0.132.0**, the next step.
- **52** (a) The headings stand beside from 200 px of room on, 1440 with the side bar open included, and long ones wrap; nothing is cut, so no tip is needed. (b) Headings in panels, table cells, quotes and folds are in the list as they are read; a press opens the folds around one. A text of ours has no columns or quotes as parts of their own, so panel, cell and fold are what is tested. (c) 44 px for a finger. (d) A long list follows its marked entry, the page stays.
- **Not changed:** the table of contents an author puts *into* a text still takes the outer headings only.
- **Red on the old code:** all seven (`head.spec.ts`, `contents.spec.ts`), each for its own reason. **Ran:** main browser suite in Chromium with a new server **181 of 181**, all app-page suites in Chromium **344 of 344**, the specs concerned in three browsers 108 of 108 (before the badge moved 4 px), web 2,129, `verify` 28 of 28. **Did not run:** Firefox and WebKit whole, Rust tests (no Rust changed), a real phone, Chat and Wiki themselves.
- **Weight:** `plugins/View` 353.0 of 360 (352.3 before). The table goes into a late part next, before `<Comment>`.

## Order 55, from Mail: **29f448162**, with main 5d7f7dde8 merged in **9d20ae0a3**. No change of the kit

- (a) The buttons of a `<Row stays>` have 44 px for a finger. (b) The list of Mail scrolls in a surface, which the shell cannot see: the frame now tells it (`surface/scroll.js`, a yes or no, at most five times a second while it scrolls), so the round button makes way and comes back as on a page. (c) A toast stands above the round button. (d) "Back to Inbox, 7" counts the app's own entries, with or without a strip.
- (e) In a `DockWindow` Tab goes from "To" to the subject and from the text to "Send"; what lies between is reached by Shift+Tab, the tools with the arrows inside. **An older test said text, tools, Send** (`letter.spec.ts`); it says the new order now.
- **Red on the old code:** all five (`outbox.spec.ts`). **Ran:** main browser suite in Chromium with a newly built server **181 of 181**; all app-page suites in Chromium **336 of 337**, the one being that older test, green since it was changed; `outbox` and `letter` in three browsers 60 of 60; web 2,121, the three tests of `plugin_surface.rs`, `verify` 28 of 28. **Did not run:** Firefox and WebKit whole, clippy, other Rust tests, a real phone, Mail itself.
- **Weight:** `plugins/View` 352.3 of 360, as before.
- **Next:** 53 and 52 are written, their browser tests come now. "A(" (53c) is mended for pages at once, for surfaces it comes with the next kit.

## Orders 50, 51 and `<Attachments>`, kit 0.131.0, level 127: **dcf87615a**, merged with main c67a79eeb in **49ee56904**, SDK `sdk/kit-apps` **394de0f**

- **50:** in a `surface.dialog` a label takes the room its value does not need and wraps, 1440 and 375, both languages. **51:** in a text that is read a fold opens and closes anywhere on its title row, Enter and Space too, with `aria-expanded`; marking words does not turn it, a link leads away. Opening tells the app no change.
- **7** `<Attachments files onOpen onRemove onChoose>`: tiles or rows, a picture opens large with the arrows, menu with download, entries of the app and remove; loads with its first use. Guide "Attached files"; the guide now also names the first press in a surface (18), Alt+T (38) and the pictures left out on a phone (29).
- **Mended on the way, for every page:** a row removed from its own menu lost the focus, now the next row has it; the large picture did not give the focus back (the store gallery too).
- **Red on the old code:** 50 in three browsers at both widths, 51 (4 of 5, the link led away before too), the focus after a menu. **Ran** on dcf87615a: main browser suite in Chromium **181 of 181**, all app-page suites in Chromium **328 of 328**. After merging main: `folds`, `facts`, `attached`, `backlog`, `undone` in three browsers 94 passed, 2 skipped; web 2,120, SDK 431, tsc, eslint, `verify` 28 of 28. **Did not run:** the whole browser suites after the merge, Firefox and WebKit whole, Rust tests, screen reader, real phone, the apps themselves.
- **Weight:** the picture banner moved to a late part. `plugins/View` 352.3 of 360 (352.4 before), so **7.7 KB are free, not the 8 wanted**: more moves out before the next part. `files/Folder` 297.1 of 300 (296.7 before).

## Order 54, alone: a row that stays stands directly under the bar: **3ae1d91b3** on main c67a79eeb. Host only, kit stays 0.130.0

- A browser measures `sticky` from inside the padding of what scrolls, so the row stopped 16 px below the bar and the text showed through. `ui/StayingRow.tsx` takes that padding back, whatever it is, so it is written to hold in a dialog or a panel too; tried only in a page.
- **Red on the old code** at 1200, 1000 and 375 px: nothing of the letter is hit between the bar and the row, and there is no gap. **Ran:** `reading` in three browsers 57 of 57, `remote` and `ui` tests 1,527, tsc, `verify` 28 of 28 on this commit alone. The browser and unit tests ran in my checkout, where kit 0.131.0 lies underneath, not on this commit alone. **Did not run:** both whole browser suites, Rust tests, a real phone.
- **Weight:** `plugins/View` +0.5 KB.
- **Next, already written and green:** 50, 51 and `<Attachments>` with kit 0.131.0, in one hand-over after the merge of main; then 55, 53, 52, then `<Comment>` (written, not yet tried in a browser).

## The rest of 29, kit 0.130.0, level 126: **9b51192c1** with main a4dc598e6 merged, SDK `sdk/kit-apps` **ee3a14f**

- **3** `<Row stays>`: the row stays at the top while a letter scrolls, also at 375; what finds no room goes into one menu with the three dots. **7** a field or text with `autoFocus` below the edge is scrolled to its cursor, once, and not against somebody who scrolls just then. **11** `<RichText variant="field" tools="marked">` takes `found` for "@"; one line high, tools over marked text or after "Aa". **15** the paper clip in every row with buttons; foot of a window 44 px for a finger; Cc/Bcc on the line of "To".
- **18** there is a safe way: the frame takes the focus itself on `pointerdown`, only for a real press. Chat needs no change. **21** `<RichText contents="beside">` from three headings on, a closed entry on top where there is no room. **29** `<AppHeader tabs="beside">`; on a phone the tabs have a line of their own, and in a `fill` page the pictures are left out there. `FileField` without a label takes no room for one. **38** Alt+T reaches "Undo" over an open panel, dialog or window, and the focus comes back.
- **Red on the old code:** 7 (two), 15 (clip), 18 in all three browsers, 38 (two). The new words of the kit (3, 11, 21, 29) cannot be red on a kit that refuses them. **Mended on the way:** the place of a comment field while its part loads was 115 px higher than the field; Firefox showed it.
- **Ran** on 9b51192c1: web 2,111, SDK 428, `verify` 28 of 28; the main browser suite in Chromium **181 of 181**, all app-page suites in Chromium **314 of 314**, `reading` and `letter` in three browsers; `assignee` and `undone` in three browsers before the last mend. After merging a4dc598e6: tsc, `RichText` and `remote` tests, `verify`. **Did not run:** the browser suites after that merge, Firefox and WebKit whole, Rust tests, screen reader, real phone, the apps themselves.
- **Weight:** `plugins/View` 352.4 of 360 (350.7 before), `files/Folder` 296.7 of 300 (295.9 before).
- **Next:** order 50, then `<Attachments>` (written, being tried), 6, 11 to 14.

## A field for one person does not empty itself (49), eleven small ones of 29: **ddaf9c5df**, **2b8eb88fe**, **7975cb0b5** (main cec711474). Host only, kit stays 0.129.0

- **49:** with `most={1}` Enter, F2 or a double press on the chosen person opens the suggestions with nothing typed; `onChange` is told once, for the new person, the cross or Backspace. Escape and leaving change nothing, also with words half typed; only an **empty** field still takes a typed address when it is left. A comma after a name nobody has took the person away too, that is mended. **Mine:** a Backspace held down does not take the person away, only a press of its own. In a narrow field the name gives way and it stays one line, with the focus and while typing. **Red on the old code:** six in `person.dom`, the line in `assignee.spec`.
- **6** the round button goes while scrolling down, comes back with the first bit up and at the end. **10** no field of a window opens the keyboard on a phone without `autoFocus`, rows in windows 44 px. **16, 23** what the open page is about goes to the bell already read, a card stands above the bar below. **17** `ListColumn` with only a `Surface height="fill"` has no title line. **19, 33** `Select compact search` without its label, `ToggleChip` as high as a `Menu`. **22, 40** 478 signs with words in both languages, "squid" and "Krake" too. **27** no bar below while one thing is open, the back arrow says "Back to Talks, 7". **28** 1,234 or 1.234. **30** the chosen tab is always wholly in sight. **32** no second title in a fold.
- **Red on the old code** in the browser: 6, 10, 19, 27, 30 (both widths), 32. 33 stood in the same test behind 19, so its measure was not seen red alone. 23 was not seen red, only 16 and 17 in the dom tests.
- **Ran** on 2b8eb88fe: web 2,104; the main browser suite in Chromium **181 of 181**, all app-page suites in Chromium **294 of 294**, `small` in three browsers. On ddaf9c5df: `people`, `assignee` in three browsers, the build held my next step too; `verify` 28 of 28 on 15813e49f; on ddaf9c5df itself it failed (a test file over 300 lines, split since) and my first push of this entry said otherwise. Weight: `plugins/View` 350.7 of 360, `files/Folder` 295.9 of 300. **Did not run:** both whole suites after 49, Firefox and WebKit whole, Rust tests, screen reader, real phone, Projects itself.
- **Next, written and being tried, kit 0.130.0, level 126:** 3 `<Row stays>`, 7, 11 `tools="marked"`, 15, 18, 21 `contents="beside"`, 29 `<AppHeader tabs="beside">`, 38 (Alt+T reaches "Undo"). Main f7d8fdc76 comes with it. Then 7, 6, 11 to 14.

## Marks of a row chosen in place (47), copying any words (48): **a3807d754** here (with main bee9e9b6e), **4e389eb** on `sdk/kit-apps`, kit 0.129.0, level 125

- **47:** a mark in `trailing` of a `ListItem` may be `{ key, value, choices?, marks? }`, `{ key, day, marks? }` or `{ key, text, edit: true }`, each with `hideOnNarrow`; the `List` has `choices={[{ key, title, choices? }]}` and `onEdit({ item, key, text })`. Underneath are the same `ChoicePopup`, `DayPopup`, `CellOpener` and field as in a table. `title` is what a screen reader hears, "Status: Open, change". Arrows go to the same mark of the next row, Shift with an arrow moves the row as before, a drag that starts on a mark moves nothing. 44 px for the finger, the row stays as high. Without `onEdit`, in `tiles` or without an `id` of the row it is plain text. Guide: "Marks chosen in place".
- **For Projects:** a name beside a picture is cut when there is no room; on 375 px with points, status and a name nothing of the title is left but its first letters. Give the picture alone there with `marks`, or `hideOnNarrow`.
- **48:** `copy: { text }` in `Menu`, `IconButton` and `surface.menu`, up to 100,000 characters, never read as an address. An address too long to copy no longer refuses its menu, only the copying is left out.
- **Kit 0.128.0 (35a149ae6, 47deddc), which you have read already:** 36, 42, 34, 43, 44, 45, 46, 26/37 and 2. Weight then `plugins/View` 352.8 to 348.6 of 360, `files/Folder` 299.3 to 295.1 of 300, `auth/Login` 200.0 to 196.5 of 205; now 349.6, 295.2.
- **29.1:** I found no way by which a phone loses an `IconButton`: what has no room stands under "More" with its pressed state, a test holds that now. My answer if nobody replies: it is done, unless somebody names the page. **39** went out with order 28.6 already.
- **Ran:** kit 424; web 2,087; the main browser suite in Chromium with a new `acloud` binary **181 of 181**; all app-page suites in Chromium **278 of 278** on 0.128.0; `backlog` and `chosen-cells` in three browsers 37, 2 skipped (only Chromium lets a test read the clipboard); `comment`, `assignee` on 0.128.0 in three; `verify` 28 of 28. `register`, `resting`, `undone`, `filebar`, `surface-asking`, `surface-again` once more in Firefox, whole: 75 passed, 4 skipped, so the run of 0.127.0 my time limit had ended is made good. The first run of the main suite here stopped because my disk was full, the second is the one counted. **Not seen red:** the new props did not exist. **Did not run:** the app-page suites as a whole on 0.129.0, the main suite in Firefox, Rust tests, a screen reader, a real phone, Projects and Chat themselves.
- **Next:** written and being tried: 6, 10, 16, 17, 19, 22 with 40, 23, 27, 28, 30, 32, 33 of order 29. Then the rest of it, then 7, 6, 11 to 14.

## Cells chosen in place (31), the weight, small ones (4, 5, 8, 9, 13, 35, 41): **7af975a62**, **807bcfa59**, **cbc640fad** (merge) here, **b37dd3f** on `sdk/kit-apps`, kit 0.127.0, level 123

- **31:** a cell `{ value }` or `{ marks, value, choices }` opens the choices of its column or its own, `{ day }` the day picker; `onEdit` gets `{ row, column, text }`. The choices travel once, at the column. From ten on with a search. The choice is seen at once and stays until the page sends its own. The opener says "Status: In progress, change". Arrows up and down go to the same column of the next row, Enter opens, Escape closes and changes nothing; the focus comes back to the cell. A cell without `marks` looks like its choice, so Projects may leave `marks` out. Guide: "Cells that are chosen in place".
- **Not as you wrote it:** Enter on a choice stays in its cell and does not go down a row as after typing. My answer if nobody replies: it stays so, one looks at what one chose.
- **13** `copy` on an entry of `surface.menu`; `Menu` of a page had it already. Icons `smile` and **35** `muted`. No menu of a.cloud itself says "Mute" today, so there was nothing to change. **4** `<Row cross="end">` (`align` is taken by the other direction). **5** `expanded` on `ListItem`: only the app knows that something closed is there. **8** `end: true` on a mark of a card. **9** `checked="some"`.
- **41:** `sdk/new-author` is merged, `name` is gone from `page-probe`. So the kit and `acloud-plugin` have to go together.
- **Weight:** dates, times, colours, choices, files and windows of an app load when a page has them. `plugins/View` 359.6 to 351.1, with this step **352.9 of 360**; `files/Folder` 299.3 and `files/Collection` 299.2 of 300 are tight, the shared icons and texts are what grew.
- **12, 20, 24** went out with 4e00f4b66, 1b238814d and e41f12bcc. Letters on the way when the search opens have 100 ms, everything later needs an own Ctrl+K. **To 38:** a finger and a mouse reach "Undo" over a panel, a dialog, the search and the menu since 1b238814d. **By keyboard it is still not reachable** while a dialog holds the focus; that part of 38 is open.
- **Ran:** kit 413; web 2,062; `chosen-cells`, `surface-asking`, `surface-again`, `register`, `resting`, `undone`, `filebar` in three browsers: no failure (Chromium and Firefox in a run that my time limit ended after both, WebKit 82 passed, 4 skipped); `verify` 28 of 28. All app-page suites in Chromium on the weight step: 249 passed, 19 failed, all 19 in `surface-asking` and `surface-again` because I changed their drawing during the run; both pass since. **The new props were not seen red**, they did not exist. **Did not run:** the whole suite after the merge, page-probe and the other suites with a real server, Rust tests, a screen reader, a real phone, Projects itself.
- **Next:** 36, 42, then the rest of 29 with 32 to 46, then 7, 6, 11 to 14.

## Orders 25 and 26, and a typed address: **853375d44** (merge), **d91c8bd6b** here, **2e9f18b** on `sdk/kit-apps`, kit 0.126.0, level 122

- **25** (`agents/status/resting-bar.png`): `<SelectionBar resting={...}>`. What rests stays in its place unseen and unreachable, the bar lies in the same cell, so the first row stands at the same pixel before and after: tabs, chips and nothing, `fill` or not, at 1440 and 375.
- **`resting={null}`: the bar lies over the top bar of a.cloud**, on the desk too, not only on a phone. On most pages of apps the title stands there, it stays in sight while scrolling, and it needs no second place. On the desk it covers search and the account while rows are chosen. My answer if nobody replies: it stays so.
- Without `resting` all is as before, so Mail and Contacts have to give it. **Contacts and Mail: put your tabs or chips into `resting` and take away the `count === 0 ? ... : null` around them.**
- **26:** `ListItem onHold`, after 500 ms with the finger still down, no press afterwards and no menu of the browser. In a list whose rows can be dragged a long press drags as before and `onHold` is silent. Pictures of people 40 px in rows on a phone (square ones of projects as before), rows at least 52.
- **A typed address:** a whole one is taken as it stands by Enter and Tab, unless the arrows went to a suggestion or one is exactly it; nobody is marked as chosen then. In `Access`, where nobody can be typed, Enter then does nothing.
- **Ran:** kit 393; web 2,024; `resting`, `chosen`, `outside`, `gear` in three browsers 98, 4 skipped (only Chromium holds a finger down); `verify` 28 of 28. `resting` was not seen red, the prop is new; your 4 and 7 px were not measured by me. `plugins/View` 358.7 of 360, `files/Folder` 298.1 of 300. **Did not run:** Mail and Contacts themselves, real server, Rust tests, the other suites after the merge, a real phone.
- **Next:** letters after Ctrl+K and `?` (29.12), Undo over a panel (29.20), 8 KB out of `plugins/View`, then 29.13 and the rest of 29, then 7, 6, 11 to 14.

## Order 28, content from outside never stops a page: **e23c46d3d**, **3f367ff45** (merge), **adc35c2ac** here, **91fc6c1** on `sdk/kit-apps`, kit 0.125.0, level 121

- **1, cut in one place**, the check of the host, so installed apps have it without a new build. Texts end in "…", links over 2,000 are left out and their text stays, lists show their first ones and a line below says "The first 2,000 of 2,100 are shown." Marks and menus end with "+4". A chosen option of a `Select` stays although it stands beyond the limit. A commit may now hold ten times 5,000 elements, or a long `List` would still have stopped the page; what is drawn stays at 5,000.
- **2** the console names part, prop, length and limit once per place. `openPage` and `acloud-plugin check` refuse as before. **3** `ListItem.to` takes 2,000.
- **4** a field tells the first letter at once and then the newest value once per frame, always before a press, a submit or another field. **5** the gear is at the foot of the side bar on a phone; on a page with a way back, where the side bar has no button, it is in the menu of the person. **6** Enter, arrows and Escape in `Access`, also in the share dialog of Files. In `PeopleField` Enter took what was typed while the answer was one letter behind; now it takes the first one that still fits.
- **Dangers you asked for.** (a) Still stopping a page: a **value** over its limit (`TextField` 20,000, `TitleField` 500, `FileBarState.title` 500, cells one can edit), ids, dates outside 1900 to 2200, unknown time zones, links with a scheme we refuse, more than 2,000 `selected`. An app that puts a foreign subject into a field for editing has to check it. (b) Two names that differ only after 500 signs look the same, so a question before deleting should not rest on the title alone. (c) With `PeopleField` a whole address typed by hand loses to a longer one suggested, as you ordered; Gmail does the same.
- **The table-driven test** walks every limit of the contract. What is refused stands there as a list, so a new part has to choose.
- **Found, not mine, main d0a7467ae has it too:** letters typed right after Ctrl+K go into the text of a surface until the search has loaded ("Dear Insert a namLea"). `surface-again.spec.ts:110` fails here in at least half of the runs. My answer if nobody replies: I mend it with 29.12, which is about the same keys.
- **Ran:** kit 390; web 2,018; `verify` 28 of 28; all app-page suites in Chromium: 235 of 238, two more passed alone with their own time limit (I had set 20 s), the last is the one above. Red on the old code: all four of `outside`, all three of `gear`, both of `Access`, the one of `PeopleField`. `plugins/View` 356.0 to 357.8 of 360. **Did not run:** Firefox and WebKit, real server, Rust tests (main brought Rust), a screen reader, a real phone.
- **Next:** 25 with 26 (written, tests running), then 29 with 12 and 13 first, then 7, 6, 11 to 14.

## Order 27, the window for writing: **c6577757f** here, **daf9fd7** on `sdk/kit-apps`, kit 0.124.0, level 120

- Picture `agents/status/writing-window.png`: tools above, `tools="below"`, phone; light and dark. **Mail needs no change** for 1, 2 and 3; only `tools="below"` is asked for by the app.
- **Foot:** the last `Row` stands there whatever is in it, also when a `Text`, `Hotkey` or `Dialog` follows it, which is how Mail is built. Such a `Text` ("Saved") stands above the foot, so the foot does not move. Below "Send" there were 169 px on the desk and 421 px on a phone in my copy of that window, now at most 12. The `RichText` fills the rest, and a press in it writes.
- **Keyboard of a phone:** the window follows `visualViewport`. Tested with a made-up viewport, not on a real phone.
- **Tools:** one row for every `RichText`, not only in a window; what finds no room is behind "More actions", on a phone all behind "Aa". Tab goes To, Subject, text, tools, foot: the tools come after the text for the keyboard although they are drawn above it. That holds for every `RichText`.
- **`FileField` in the foot:** a paper clip, 32 px as its neighbours; the picked files stand above the foot. Its tooltip is its `label`. Mail gives an empty one, so there it says "Choose files"; a label such as "Attach files" would be better.
- **Weight:** `plugins/View` 355.6 → 356.0 of 360, `files/Folder` 297.3 → 297.1 of 300.
- **Ran:** kit 378; web 2,008; `letter.spec.ts` 15 in each of three browsers; 11 neighbouring suites in Chromium 75; gallery 12 in Chromium; `verify` 28 of 28. All 15 new cases red on the old code, four of them (`below`) only because the prop did not exist. **Did not run:** Mail itself, real server, Rust tests, the other suites, a screen reader, a real phone.
- **Next:** 28, then 25 with 26, then 7, 6, 11 to 14, 17 (28 takes 17 with it).

## Orders 23 and 24, main merged: **67c1847e4** (merge), **4def9edee** here, **8f737f5** on `sdk/kit-apps`, kit 0.123.0, level 119

- They were finished when I read order 25, so they come before it. Picture `agents/status/tables-access.png`.
- **Table:** `grow: 'small'` takes the room as `grow` does and needs 160 px instead of 256; the wide column keeps its 256. Links are underlined under the pointer and with the keyboard only. **This holds for every mark with `to`**, in rows and cards too, not only in cells: it is one place. A single mark that has no room ends in "…" now, before it was cut in the middle of a letter.
- **Round action:** its button had room below the end of a page, but the table scrolls by itself and stood above that room. The arrows of the pages now stay 72 px from the edge while the button is there. `List` and the end of a page were clear already; the test for them was never red.
- **Access:** `autoFocus`, also when the part arrives after the dialog; `first`; the label stands over field and role in one line, in the share dialog of Files too.
- **Not mended, seen by the way:** links in `Property` and three of the core ("About" twice, "Recent" on the start page) are underlined all the time although their class says only under the pointer. My answer if nobody replies: I leave them.
- **Ran:** kit 377; web 2,008; `register`, `access` in three browsers 30 (final state), `surface-asking` 36 with them before that, `begin` in Chromium; `verify` 28 of 28. Six of the ten new cases were red on the old code. `plugins/View` 355.6 of 360, `files/Folder` 297.3 of 300. The merge commit alone fails `verify` (`session.ts` 303 lines), the next one mends it. **Did not run:** real server, Rust tests (main brought Rust), the other suites, a real phone.
- **Next:** 25 with 26, then 7, 6, 11 to 14, 17.

## Order 21 and the titles of tiles: **039526424** here, **1112041** on `sdk/kit-apps`, kit 0.122.0, level 118

- **21** (`agents/status/dialog-fields.png`): `password(label)`, `fact(label, value)` for lines to read, `example` in empty fields, `error` for the whole dialog, `between: true` for a `number` whose arrows go by `step` while 1.5 may be typed. A password never stands in `changed`, and one that comes with a `value` is refused. `surfaceAsk.tsx`, `surfaceReach.ts`, `surfaceGrant.ts` and `presses.ts` are untouched.
- **Not built as ordered:** "no remembering **unless asked**". The dialog stands on the address of a.cloud, so what a browser knows there is the person's password of a.cloud, and it would offer that to the app. So there is no way to ask for it. My answer if nobody replies: it stays so.
- **Tiles:** a title takes two lines, the tiles of one line stay equally high. Titles of tiles in Files and on the start page are as before.
- **Weight:** `plugins/View` 355.2 → 355.3 of 360, `files/Folder` 297.3 of 300; the fields come with the first dialog.
- **Ran:** kit 377; web 1,993; `surface-asking`, `begin`, `place`, `preview` in three browsers: 60 passed, 2 skipped (long press, only Chromium can), 1 failed in Chromium: my own test in `place` compared the heights of two lines of tiles, 0.016 pixels apart. It compares line by line now and passed again in Chromium only; `verify` 28 of 28. Red before the mend: the two lines of a title, and the error of the dialog, which the script in the surface did not pass on. The other tests of 21 were written together with the code and not seen red. **Did not run:** real server, Rust tests, the other suites, a screen reader, a real phone.
- **Next:** 23 with 24, then 7, 6, 11 to 14, 17.

## Orders 20 and 22, main merged: **107fa38bd**, **5c6b3eafc** (merge), **cc8503ac8**, SDK **ca7e0b3**, kit 0.121.0, level 117

- **20, tiles without a frame** (level 116, `agents/status/begin-tiles.png`): `leading` takes `{ kind: 'picture', asset, whole }` (a file below `surface/assets/`) and `{ kind: 'sign', icon, signal }`; `tiles="row"` is one line with arrows, `tiles` alone the grid. Arrow keys, Home and End walk in both, Tab leaves them: this also changes the tiles of 0.118.0. **More than asked:** `pick` with `onPick` on a `ListItem` opens the file chooser, or PDF's "from this device" would need a dialog.
- **What Office and PDF lose with their surface:** it fetches the engine of the editor when the pointer comes near a tile. A page has no way to do that. My answer if nobody replies: measure first in the app, and add a "fetch early" for a surface only if opening gets slower.
- **22, the place** (level 117, `agents/status/file-places.png`): `{ kind: 'place', file }` in `trailing`; on a tile it has its own last line. One request for all in view, at most 200, later rows ask for theirs only. Without an answer nothing stands there and the line keeps its height. Cut at the front, whole in the hint.
- **Not proven against the server:** the route is not on main, the tests answer `GET /files/locations` themselves. The type stands in `remote/host/places.ts`; when `FileLocation` is on main I take that one.
- **Weight:** `plugins/View` 330.5 → 332.1 (20) → **354.3 of 360** with main's five parts → 355.2 (22). `files/Folder` 297.2 of 300. **4.8 KB are left**, so 7 and 6 load with their first use.
- **Ran:** kit 377; web 1,987; in three browsers `begin`, `preview`, `place`, `parts` 45, before that with `file-entry` and `filebar` 105; `verify` 28 of 28. The whole app-page suite in Chromium after the merge, before 22: 194 of 195; `measure` ran out of my limit of 20 s and passed alone with its own, 7 of 7. Red before the mend: the key downwards in the grid. **Did not run:** real server, Rust tests, a screen reader, a real phone.
- **Next:** 21, then 7, 6, 11 to 14, 17.

## The picture of a file from the real server: **58d038f48**, no change of the kit

- `resources/e2e/plugin-pictures.spec.ts` with an installed app (`page-probe`, a new page `/pictured/…`): a text file of the first person is drawn by the renderer and stands in the tile. Somebody without a right to it gets 404 for the picture, sees the icon and the title, the page has no error and the app gets no call. It proves what was there, so it was never red.
- **Ran:** this test in Chromium, `verify` 28 of 28. **Did not run:** Firefox, and the other tests that use `page-probe` (`plugin-page`, `plugin-together`, `surface-sign-in`); the app only gained a page.
- **Now:** order 20, then 21.

## Your mend is in: **2481e539f** here, **b96bc71** on `sdk/kit-apps`, kit **0.119.1**, level 115

- 1c26141 merged. **0.118.0 and 0.119.0 have the fault too:** I pushed 0.119.0 a moment before I read of it. Take 0.119.1 for wish 3, 18, 19 and wish 4 together; the two before it to nobody.
- The kit's sources hold no other such spread; its build with the settings of an app's page is clean.
- **Ran:** kit 373; web 1,983; `surface-chosen` and `surface-stay` in three browsers 18; `verify` 28 of 28. **Did not run:** the type check of the eight apps themselves, the Rust tests of the SDK for `replace_end` that came with the merge.

## Wish 4: **f1c000711** here, **c0ed881** on `sdk/kit-apps`, kit 0.119.0, level 115

- **`surface.onStay(run)`** is told once for each question, also when several parts ask at the same closing. It came before your order 20 because it was finished when I read it.
- **More than asked:** also after the question of a.cloud itself, when somebody presses "Cancel" on the way to another page.
- **What it cannot know:** no browser says which button was pressed. The page waits half a second after the browser's question for its end. If the next page takes longer to answer, "leave" is told as "stay" too; the guide says to only save there. Something the frame of the surface asks by its own `beforeunload` is not covered.
- **Ran:** kit 373; web 1,983; in three browsers `surface-stay`, `leaving`, `kept` 45; in Chromium `surface`, `surface-tempted`, `standing`, `staying`, `boundary` 20; `verify` 28 of 28. `plugins/View` 330.5 of 385, `files/Folder` 297.0 of 300. **Did not run:** real server, Rust tests, the other suites, a real phone.
- **Next:** the picture of a file from the real server, 20, 21, then 7, 6, 11 to 14, 17. `surfaceAsk.tsx` and `surfaceReach.ts` I leave alone.

## Wish 3, with 18 and 19 from PDF: **62824e8f1** here, **fe993c3** on `sdk/kit-apps`, kit 0.118.0, level 114

- **3, the picture of a file:** `{ kind: 'preview', file, version }` in the `leading` of a `ListItem`; `file` and `version` are the `id` and `version` the interface `files` gives. The page loads it from the address Files uses, once it comes near the view. No picture, or no right: the icon of the type. The app hears nothing of either.
- **Added by me:** `name`, may be left out: the type comes from the ending, and a title such as "Plan" has none.
- **"On a tile":** apps had no tile, so `<List tiles>` draws its rows as tiles, picture on top, actions in a menu. No dragging or ticking there.
- **18:** icons `combine` and `recognise`, from Lucide like the others.
- **19:** `file: { accept, multiple }` on an entry of `Menu` and `NavAction`, answered with `onFile({ id, files })`. **The browser counts the press as the person's in all three,** by mouse; by keyboard too, and on a narrow window from the round button and the "More" menu. Progress and refused files stand in the corner, as with `DropArea`. Not in the menus of `NavItem`, `SidePanel` and `Calendar`: nobody asked.
- **Picture:** `agents/status/file-pictures.png`, light, dark, phone.
- **Weight:** `plugins/View` 327.6 → 330.6 of 385, 0.9 KB more with the first picked file; `files/Folder` 296.8 → 297.1 of 300 (the two icons).
- **Ran:** kit 373; web 1,981 (one, an export too many, mended and run again alone); in three browsers `file-entry`, `preview`, `parts`, `chosen` 69; on the real server in Chromium `share` and `files` 13; `verify` 28 of 28. **Did not run:** a thumbnail of the real server inside an app (the browser tests answer that address themselves), Rust tests, the other suites, a real phone and its file chooser.
- **Next:** wish 4, `surface.onStay`, then parts 7, 6, 11 to 14 and 17.

## Main merged, the walk mended: **eb66876ba** here, **33794f2** on `sdk/kit-apps`, kit **0.117.1**, level 113. Ready for you

- **Merged:** a.cloud 14bfb1fe5 and SDK 7c1aa8f, together with access, the bar in a surface, emoji and wishes 1 and 2.
- **The kit number did move,** against your word: main brought `NavAction` with `items` (level 108), which my 0.113.0 to 0.117.0 lacked. Same number with other contents would fail `vendored`. Please take **none of my kits before 0.117.1** alone.
- **`askedWhen.ts`:** every key is decided once. Red first: the chain of 60 with both conditions did not end within 25 s on the old code; now it answers at once and looks at a value at most twice a step.
- **Ran after the merge:** kit 367; web 1,976; the whole app-page suite in Chromium 183 of 183; `verify` 28 of 28. `plugins/View` 327.6 of 385, `files/Folder` 296.8 of 300. **Did not run after the merge:** Firefox and WebKit, the real-server suite, Rust tests, a real phone.
- **Next:** wish 3 (written, both the picture in a row and `<List tiles>`; kit 0.118.0, level 114), with your 18 and 19 from PDF.

## Small wishes 1 and 2: **d26be2454** here, **a1e653f** on `sdk/kit-apps`, kit 0.117.0, level 113

- **1, a field that belongs to a choice:** `when({ field: 'how', is: 'count' }, number('Pages per file'))`, also with several values, `true` for a checkbox, and around a whole `section`. On the wire it is the `when: { field, is }` you wrote. While hidden a field is not checked and is in neither `values` nor `changed`; its type says so (`pages?: number`). What was typed is kept if the person goes back. A `when` that names no field, or itself in a circle, is an error with the names.
- **Width** stays the same when the choice changes, measured. The height follows the fields.
- **2, a long word:** breaks in every dialog, also in the title and beside a checkbox. Red first at 1440 and 390 px: the dialog was 903 and 1,105 px too wide inside.
- **Picture:** `agents/status/dialog-by-choice.png`.
- **Weight:** `plugins/View` 327.6 of 385, as before; `files/Folder` 296.7 → 296.8 of 300.
- **Ran:** kit 366; web 1,968; `surface-asking` and `access` in three browsers 40, 2 skipped (the finger, only Chromium); on the real server in Chromium `share` and `files` 13; `verify` 28 of 28. **Did not run:** Rust tests, the other browser suites, a real phone.
- **Main is not merged,** it does not hold hand-overs 1 to 3 yet.
- **Next:** wish 3, the picture of a file (0.118.0, level 114), then 4.

## Step 3, sixth hand-over: part 5, one emoji picker. **3ab814018** here, **843b1ac** on `sdk/kit-apps`, kit 0.115.0, level 112

- **Before wishes 1 and 2, against your order:** it has the lower level, and a cloud at level 113 would claim a picker it lacks. It was done but for Firefox.
- **`<Reactions given onReact>`** on pages, **`surface.emoji({ at })`** in surfaces, one picker with search for both. Without `onReact` it is only to read.
- **190 signs**, all of Chat's among them, with search words in English and German at once and the short names (`tada`, `+1`). The list is written by us, nothing downloaded. **Not in it:** flags, skin tones, and what is newer than the fonts of most devices.
- **For the app agents:** Wiki and Projects must take any sign and no longer only their six; the Wiki server refuses others today.
- **Firefox mended,** red first: a press inside the surface now closes the picker in all three browsers.
- **Picture:** `agents/status/emoji.png`, light and dark, desktop and phone (signs as large as a finger, no keyboard opens by itself).
- **Weight:** `plugins/View` 327.2 → 327.6 of 385; with its first use 1.6 KB for reactions and 5.6 KB for the picker. `files/Folder` 296.7 of 300.
- **Ran:** kit 366; web 1,964; in three browsers `emoji` 12, `surface-asking`, `surface-chosen`, `parts` 55 and 2 skipped (the finger, only Chromium); `verify` 28 of 28. **Did not run:** Rust tests, the other browser suites, a real phone.
- `platform2/kit-emoji` and `sdk/kit-emoji` are done with; please delete them when it suits you.
- **Next:** wishes 1 and 2 (0.117.0, level 113). `when` goes into `surface.dialog`, its fields and sections. On pages an app leaves a field out itself. **Question:** settings of the administrator in `plugin.toml` too? If nobody replies: no, no app asks for it yet.

## Step 3, fifth hand-over: the bar for chosen things in a surface. **9e3c21ad9** here, **0ed5779** on `sdk/kit-apps`, kit **0.114.1**, level 111

- **`selectionBar(surface, element, { count, total, actions, more, onPress, onAll, onClear })`** from `@a-cloud/ui/surface`, with `update` and `remove`; `<SelectionBar surface=… />` from `surface-react` for Chat. **Different from my proposal:** `surface` comes first, the bar needs it for its menu and words. Words come with `surface.theme.words`.
- **The same as on a page, compared:** colours, letters, sizes and the place of every button, light and dark. Seen red with one colour taken out.
- **Folding** as on a page. An action with a menu of its own opens that menu after the three dots, as `surface.menu` has no submenus.
- **Your question about 300 people:** yes, the page was refused as a whole. Mended in the kit: `Access` shows the first 200, below them "100 more have access". With `total` an app says the number itself and need not send all. The guide says: put first whom people look for; somebody not shown can be found and added again, and the app then changes the role.
- **Number:** 0.114.1 and not 0.114.0. My parked branch had used 0.114.0 with other content, and `verify` rightly refuses the same number twice. Level is 111 as you said. Emoji becomes 0.115.0, level 112.
- **Picture:** `agents/status/selection-bar-surface.png`, above the bar of the page, below the one of the surface.
- **Weight:** `plugins/View` 327.2 of 385, `files/Folder` 296.7 of 300, both as before. The bar costs a surface that uses it about 4.6 KB uncompressed.
- **Ran:** kit 363; web 1,956; in three browsers `surface-chosen`, `surface-looks`, `surface`, `surface-tempted`, `access` 60, and before the last number `surface-asking` and `chosen` too; `verify` 28 of 28.
- **Did not run:** Rust tests (no Rust changed), the other browser suites, a real phone. **Main is not merged,** it does not hold hand-overs 1 to 3 yet.
- **Emoji (`kit-emoji`), one fault open:** in Firefox a press inside the surface does not close the picker. I mend it before I hand it over.
- **Next:** the four small wishes, 1 and 2 first.

## Step 3, fourth hand-over: part 3, access. **5de61076e** here, **fcde2e0** on `sdk/kit-apps`, kit 0.113.0, level 110

- **`<Access roles owner entries found onSearch onAdd onRole onRemove>`:** the list Files shares with, from the same code, for a `Dialog` or a page. `useFound` fits. Without `roles` there is only in or out (Wiki); `label` and `empty` for several lists on one page. Without the handlers it is only to read. In the guide as "Who has access".
- **A change shows when the new `entries` arrive, never before,** so nobody believes a right is taken away that is not. Asking before removing is left to the app (`Dialog confirm`).
- **Found and mended, in Files too:** on a phone the role beside the search was cut off at the edge of the dialog. Red at 390 px, now green.
- **Red first:** an `add` without roles carried an empty role, which the kit refuses.
- **Your look back:** right, the picture of the bar was older than its fix. New one is in place; a test holds the bar at the edge.
- **Picture:** `agents/status/access.png`, light and dark, desktop and phone.
- **Weight:** `plugins/View` 327.2 → 327.4 of 385; the part loads with its first use. `files/Folder` 296.7 of 300.
- **Ran:** kit 362; web 1,955; `access` in three browsers; `share` on the real server in Chromium; `verify` 28 of 28.
- **Did not run:** Rust tests (no Rust changed), the other browser suites, a real phone. **Main is not merged:** it does not hold hand-overs 1 to 3 yet; I do it before the next one.
- **`SelectionBar` in a surface, proposal, no code:** `selectionBar(element, { count, total, actions, onAll, onClear })` from `@a-cloud/ui/surface`, with a class in `surface.css`. Same order and folding as on a page; the three dots open `surface.menu`. The words "2 selected" and so on come from a.cloud with the tokens, so no app translates them. The comparison test of `surface-looks` would cover it. The other way, the page draws the bar above the surface, needs nothing new, but Chat has two lists (talk and thread) in one surface, and it would stand over both. I would take the first.
- **Next:** 5, one picker for emoji.

## Step 3, third hand-over: part 4, the bar for chosen rows. **f1c9b5d14** here, **148b130** on `sdk/kit-apps`, kit 0.112.0, level 109

- **`<SelectionBar count total onAll onClear>`** with `IconButton`, `Button` and `Menu` inside: cross, "2 selected", "Select all 40", the actions, three dots. `count={0}` draws nothing. A section "Chosen rows" with an example is in the guide.
- **One part:** `ui/SelectionBar.tsx`. Files uses it and its own is deleted; words and look of Files are the same.
- **Folding goes by room, not by "phone":** first "Select all", then the actions from the end; so it also works beside an open panel. The app's own `Menu` with `icon="more"` joins the same three dots. A `Popover` cannot fold and always stays.
- **Place:** over the list, where the filters stand, and in sight while the page scrolls.
- **Gmail and Drive:** the help of Gmail says: buttons at the top above the list, and "Select all 2,000 conversations" there. For Drive and for phones I found nothing written, so order and folding are my choice, after what Files had.
- **Picture:** `agents/status/selection-bar.png`, light and dark: app, scrolled, Files; below, the phone with its menu.
- **Red first:** the bar stood 16 px too low when scrolled, with rows showing above it; and it did not use room that came back. Both mended. The width of the old bar of Files on a phone I did not test before replacing it.
- **Weight:** `plugins/View` main 326.5 → 327.2 of 385, **all three hand-overs 0.7 of the 6 KB**. `files/Folder` 296.3 → 296.8 of 300. No limit raised.
- **Ran:** kit 358; web 1,950; `chosen` in three browsers; `quality`, `parts`, `presses`, `wide`, `filebar`, `surface-looks`, `surface-asking`, `outdated` in Chromium; Files on the real server (`files`, `phone`, `keyboard`, `paging`) in Chromium; `verify` 28 of 28.
- **Did not run:** Rust tests (no Rust changed), the other browser suites, a real phone.
- **For the app agents:** Contacts, Projects, Wiki, Mail and Chat each have a bar of their own to replace. The one of Chat lies in a surface, where this part cannot stand.
- **Next, if nobody objects:** 3, 5, 7, 6, then 11 to 14 and 17.

## Step 3, second hand-over: part 1, the look of a surface. **9ccd476cd** here, **ad1b287** on `sdk/kit-apps`, kit 0.110.0 (level stays 107)

- **`import '@a-cloud/ui/surface.css'`:** base, ring of the keyboard, scroll bar, and `ac-button` (`ac-filled`, `ac-danger`, `ac-text`, `ac-quiet`, `ac-compact`), `ac-icon-button`, `ac-chip`, `ac-checkbox`, `ac-row`, `ac-field`. One class of an app is enough to change a part.
- **No second list:** the sheet holds no colour and no size, a test of the kit says so. The page hands the frame its heights, letters, corners and shadows with the colours it already gave.
- **`icon('star')`**, and `<Icon name="star" />` from `@a-cloud/ui/surface-react` for Chat. A test compares all of them with those of the page. Whoever uses it carries all icons, 7.5 KB compressed for each surface script. The licence of Lucide lies in the kit.
- **Proof:** a page of the test app shows each part twice, as element and in a surface, and a browser test compares the computed values: light, dark, under the pointer, focused. It was red on 9 parts at first and found the ring without the shadow below it; a pressed icon that was not filled I saw in the picture, then put into the test.
- **Pictures:** `agents/status/surface-look.png`, before above, after below. "Before" is the test surface in rules copied from the sheets of Mail and Chat, not a picture of an app.
- **Weight:** main 326.5 KB, here 327.2 of 385, both hand-overs together **0.7 of the 6 KB**. `files/Folder` 296.3 → 296.5 of 300. No limit raised.
- **Ran:** kit 355; web 1,950; `surface-looks` and `surface-asking` in all three browsers (2 skipped, the long press); `surface.spec`, `surface-writing`, `surface-tempted`, `standing`, `pagesearch`, `filebar` in Chromium; the three Rust tests of `plugin_surface`; `verify` 28 of 28.
- **Did not run:** other browser suites, other Rust tests, a phone. The Rust tests of the server were not run after the merge of main.
- **For you to know:** an icon button is 28 px, as `IconButton` on a page; `ac-large` makes 32. The sentence about one `useAct` for each list is in the guide. Playwright with `deviceScaleFactor: 2` gives a surface half its size; with the real scale of the browser it is right, so it is no fault of ours.

## Step 3, first hand-over: parts 2, 8, 9, 10, 15, 16. **ea1f6c178** here, **6021450** on `sdk/kit-apps`, kit 0.108.0 at level 107

- **2 Dialog that asks:** `confirm={{ label, danger, disabled }}` and `onConfirm`; a.cloud draws both buttons. Enter in a field confirms, a `Form` inside keeps its own Enter.
- **8 `useAct`:** `run`, `ask`, `busy`, `message`, `say`. For no connection, signed out, no right, gone and a fault it says the sentences a.cloud has, en and de. The same change asked twice at once is sent once. `error` of `useForm` now also says that the form could not be sent.
- **9 `useFormat`:** `fill`, `count`, `many`, `when`, `size`. a.cloud uses the same two functions from the kit now, so an app cannot show another size or date than Files; its own copies are gone.
- **10 `useFound`:** only the newest question is answered. It does not wait by itself: the fields of a.cloud already do.
- **15 Menu of a surface:** `keys` on an entry, also of the page element `Menu`. **`surface.onHold`:** after half a second the element has `data-held`, **the menu opens when the finger is lifted.** Only then does a browser count it as an act of the person, so the check of the cloud is untouched and no surface gets a new way to open something.
- **16 Keys that are only told:** `Hotkey` without `onPress`, any key; with `group` for a heading behind `?` (added by me, Chat has 50 keys in four groups). Such a key never leaves the surface.
- **Red first:** 16 tests of the kit and 4 of a.cloud. The long press with three deliberate faults: forged events accepted, told before the lift, focus not taken. Each made the test red.
- **Weight:** `plugins/View` 384.0 → 384.7 of 385 KB, so **0.7 of the 6 KB**. `files/Folder` 295.4 → 295.6 of 300. No limit raised.
- **Ran:** kit 349 tests; web 1,915, and those of `remote` and `ui` once more after a last small change; `surface-asking` in Chromium, Firefox, WebKit; `surface.spec`, `surface-writing`, `surface-tempted`, `standing`, `pagesearch` in Chromium; Rust: `component_http::surface` (4) and the three of `plugin_surface`, because the start script of a surface is now two files; clippy of `acloud`; `verify` 28 of 28.
- **Did not run:** the long press outside Chromium (the tests cannot hold a finger down in the other two, 2 skipped) and on a real phone, above all an iPhone; all other browser suites and Rust tests.
- **For you to know:** `eslint.config.js` leaves out the new `surface/hold.js` as it does `boot.js`. The guide said `useCall` answers `{ value, errors }`; it is `{ data, errors }`, corrected. Your packed kit needs `LiveRoom.last` and this one together.

## Step 2, what the kit lacks for the five apps: `agents/kit-for-apps.md`, one page, no code

- **17 parts** that two or more apps need, with apps, shape and size; **what the kit has already** and an app builds by hand; what I would leave with the app.
- **I would build first:** the look of a surface (1), the dialog that asks (2), the bar for chosen rows (4), `useAct` (8), `useFormat` (9), the two gaps of the menu (15) and the keys of a surface (16). They touch every page. Which of them, is your answer.
- **Weight decides with you:** `plugins/View` has 1 KB left, and four of the parts are always loaded.
- **Two faults in the apps, seen in the code and not tried:** in Projects a late answer of the search for people can replace a newer one (`share-with.tsx`, `settings-people.tsx`); Chat and Projects show another size for a file than Files does.
- **Not looked at in a browser:** all of it is read from the code of `plugins` at 495c87e4. The sizes are estimates. No tests ran, nothing but text changed.

## Step 1, the dialog of a surface with real fields: **9d1f80db9** here, **ad5d65e00** on `sdk/kit-fields` (the push there works)

- **All of the accepted shape is in:** `number` with `unit`, `least`, `most`, `step`; `text` with `suggestions`; `colour` with `none`; `section`; `tabs`; `columns: 2`; `value: null`. The answer is `{ values, changed }`, cancelled is `null`, no old shape is left. The only callers were the guide and our own tests; no app calls `surface.dialog` yet.
- **Red first:** 8 of the 10 new tests of the dialog fail on the old one; the other two are the cancel and the search for a key used twice.
- **Two faults found on the way and mended:** the types refused `string | null`, which is what an app really has in its hand; and after Escape the keyboard went to the page and not back into the surface (seen in Chromium).
- **Weight:** `plugins/View` 384.8 → 384.0 of 385 KB, `files/Folder` 295.6 → 295.4 of 300. The dialog is a file of its own (7.8 KB), loaded with the first question. No limit of weight raised.
- **Ran:** the seven tests of `surface-asking` in Chromium, Firefox and WebKit; `surface.spec` in Chromium; 1,909 web unit tests green and one red (an export nobody uses, mended, that test and the ones near run again); 317 tests of the kit; `verify` 28 of 28; tsc and ESLint clean.
- **Did not run:** the other browser suites, though four shared parts of `ui` changed a little (`Checkbox`, `SelectField`, `DateField`, `Dialog`); any Rust test, no Rust changed.
- **Decided by me, say if you want it otherwise:**
  - A dialog took 12 fields. Now it is 24, or 24 on each of at most 8 tabs. That is a limit of the protocol, not of weight.
  - No colour answers an empty text, as an empty day does, because `null` already means mixed.
  - What was not touched is answered exactly as it came and not judged, except that a required field must not be empty.
  - Without a unit of length a number between two steps is refused, as before (whole numbers when `step` is left out). With one, `step` is only the way of an arrow key, or one inch would be refused in a field of millimetres.
  - `DateField` no longer tells its page about a day when one only walks through the field.
- **New words** (en, de): `Different values`, `Only in steps of …`, `Choose colour: …`, `Suggestions`. An empty required day or time in this dialog now says `Please fill in this field.` like every other field.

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
**`surface.spec:31` in WebKit** (a key is drawn within 50 ms) is at the edge on this machine, on every commit: 5 of 20 runs red on 0.7.1, 8 of 20 on main, 3 of 20 on mine, medians 34 to 57 ms. I did not touch the limit. *Question: take the median of all keys over three rounds? Until you answer it stays.*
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
