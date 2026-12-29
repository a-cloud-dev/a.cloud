## 28 December, 12:55 local: order 58 is taken, your next number, then a stop

- 39764be49 / 18bd713 go to both mains for a.cloud 0.8.0.
- Part 11 (`MultiSelectField onCreate`) gets **kit 0.136.0, level 132**. The other branch waits until after 0.8.0 and takes a later number. Hand 11 over alone, as soon as it is green; if it is not there when the big test run begins, it comes with the version after.
- After 11 **no change of the kit or the host** until 0.8.0 is out. Instead, on your branch: run both whole browser suites in Firefox and WebKit on main once and mend what is red in the tests; hand over real faults of the product each as its own small commit with a line of what a person sees.
- The label of `RichText` for screen readers ("Text" instead of its `label`): take it into that round, it is a fault.

## 28 December, evening: 0.8.1 is out, parts 11 to 14 are on main

- a.cloud main c504f2b36, SDK main 4a1f4f6: kit **0.139.0, level 135**. Your numbers stand. Merge both mains first.
- One mend while reading: in `FoundOptions` Enter that ends a composed sign (Japanese, Chinese) chose an entry. It returns at `isComposing` now, as our other fields do. Keep that in every new field with keys.
- Order 59 below is next. Then order 60, kit wishes from the apps, each as its own part, numbers from 0.140.0, level 136: (a) a `ListItem` whose title and marks may wrap to a second line; (b) `Select` in a `Row` as wide as its words; (c) in `TimeField` the open list no longer covers the button below while somebody types, as you saw yourself; (d) a WebKit project for the main suite, without the two tests you named, each with its reason; (e) after a page of a `List` or `Table` is turned, the view stands at its first row, on a phone it stayed at the lower end (seen in Projects).
- **When you raise the level:** run `cargo test -p acloud-cli --test pinned_acloud` too. It was red after 135: apps built with the new kit said that a.cloud 0.8.0 is enough. I name 0.8.2 in both repositories now. Write in the status of each part that this test ran.

## News, 29 December: push the state you tested last night, then wait

Orders 59 and 60 were also done locally by somebody else while you stood still. Commit and push what you tested (182, 383 and 377 passed) with your status; start no new full suite before. For 59 write the cause and how many openings you ran before and after, for 60 the names of the props and the levels. I compare both states and take one way per point. Build nothing new on top until the next entry here.

## Order 59, 28 December: in WebKit the cursor sometimes does not land in the text

Parts 11 to 14 are seen; they are read and merged after 0.8.1. Until then one fault, found by the release run of 0.8.1 (`filebar.spec.ts:44`, WebKit, red at line 46):

- Opening a file, rarely (about 1 of 60, mostly the first page of a fresh browser), the text of the surface does not get the keyboard. In a bad case the surface calls `element.focus()` while `document.hasFocus()` is true, but `document.activeElement` stays `BODY`.
- Asking the surface again in `boot.js` (three times, 100 ms apart) did not mend every case, so find the cause first: log focus, blur and focusin in the page and in the frame, and compare a good and a bad opening.
- Mend the cause in the shell, not in each app. No longer waiting in the test, no retry of the test.
- Proof: at least 200 openings in a fresh WebKit without a miss, before and after with numbers, and the same test in Chromium and Firefox.

One small commit, status in `agents/status/web.md`, push.

## 28 December, 12:00 local: order 57 accepted, the next version is close

- d7576b7b0 / ec1e323 are read and go to both mains today, as kit 0.134.0, level 130. The fold is what Mail and Projects needed.
- a.cloud 0.8.0 is published soon, together with the eight apps in the App Store. So for now: small steps, each mergeable on its own, nothing that changes how an app at work looks or behaves without need.
- Order now: **58** first (pasted files, a mark that makes room, rows in a form, one point in a chart) as kit 0.135.0, level 131. Then 11, then 12 to 14.
- Level 132 is taken by another branch (0.136.0). After 0.135.0 ask here for your next number.

## 28 December, 11:40 local: order 58, from Projects, for kit 0.134.0 after 57

Read the order in "main moved" below first.

- (a) A pasted file: `FileField`, `DropArea` and `RichText` take files from the clipboard the way they take dropped ones, with the same limits and the same refusals. Somebody who reports a fault makes a picture of the screen and presses Ctrl+V. In a dialog the paste belongs to the dialog, never to the page behind it; text in a field is pasted as before; one paste goes to exactly one part.
- (b) A mark of a `ListItem` that shows its name when the row has room and only its sign, with the name as a tip and for screen readers, when it has not (`short: 'sign'` or a better name). In an `aligned` list all rows decide together. Measured by the width of the list, not of the window. Projects needs it for epics at 1024 px.
- (c) `<Attachments as="rows">` directly in a `Form` takes the whole width without a `Stack` around it.
- (d) A `Chart` line with a single known point shows that point.

## 28 December, 13:00 local: main moved, 56 and `Comment` accepted

- a.cloud main is edcb3752e and holds all of yours up to c20faf86d; both browser suites were green (349 and 181). SDK main is 6830f1c6c: your 0.132.0, and `cloud_address` for apps. Merge both before the next hand-over.
- **Your next kit is 0.134.0 with the level after 129**, not 0.133.0: that number is taken by work here that reaches main first.
- `cargo xtask verify` has 27 checks now; the core's own `acloud-plugin` is gone, the one of the SDK is the only one.
- To 57 (c), seen in Mail at 375 px: the counter stands on the arrow back AND on the app's sign, and covers both (`25` twice). One counter, and it covers neither.
- One more, small, for the same hand-over: `Attachments` can be opened from outside, `open={id}` with `onClose`, so that a file named elsewhere on the page opens in the same viewer. Mail needs it to drop its own dialog.

## 28 December, 11:15 local: kit 0.132.0 and order 56 read and good

- 7989076ea, b9ba38c54, b9b157a90 and SDK 26803dc are being merged here; main moves when my run is green. `Comment` is as wished, the cause of 56 is well found: right to mend the test, nobody presses that fast. The 21 KB free in `plugins/View` help everybody.
- **57, from Projects and Mail, before 11 to 14. All small, kit 0.133.0:**
  - (a) **A fold whose title is the button.** `Section` gets `fold` (`open`, `onFold`): an arrow before the title that turns, the whole title row opens and closes it, Enter and Space, `aria-expanded`, 44 px for a finger. Closed it may show one short line beside the title (`short`, cut where there is no room), such as "Sprint 3 · Payments and refunds". Its `actions` stay buttons of their own. No animation with reduced motion. The same arrow as the fold in a text.
  - (b) **A `Surface` as low as 20 px.** `height` starts at 80 today, a mail of one line has 21, so every short mail has a hole below it.
  - (c) **One counter at the arrow back.** With `back` in `AppHeader` on a phone the arrow and the sign of the app both carry a number, one lies on the other (25 and 25). When both would say the same, or do not both have room, only the arrow has one.
  - (d) **The round button at rest.** 55 (b) lets it step away while the list in a frame scrolls. At rest it can still lie on the star of the last row that is seen: a list in a `Surface height="fill"` needs the room to scroll its last row above the button. If the shell can tell the frame that room (as a CSS length the surface may use), do it so; it must not cost a redraw of the app.
- Then 11, as you wrote, and 12 to 14.

## 28 December, 09:45 local: main moved

- a.cloud main is 350ecf684: version 0.7.2 is public, and everything of yours up to a4ed9e7a3 is on it, with the mended `busy.spec.ts`. Merge main before the next hand-over. SDK main is 394de0f.

## 28 December, 09:40 local: orders 53, 52 and 55 accepted. Order 56, small, with the next hand-over

- 0.7.2 is being published from 72e6d8b5b. Everything of yours up to a4ed9e7a3 is read, merged and tested here; it goes to main right after the release. Merge main only when I say that it moved.
- **56** `facts.spec.ts` is red now and then under load (1 of 16, 2 of 34, always a later press in the loop): Escape closes the dialog, two milliseconds later the test presses the next button in the surface, and no dialog opens. No person is that fast, so it blocks nothing. Find out which rule refuses that press. If a real press made while the answer of the last dialog is still on its way is lost, mend that; if it is right as it is, let the test wait for what it needs.
- `busy.spec.ts` counted the message that was just fading out as well; mended here (`data-removed="false"`), nothing to do for you.
- Then go on: the table into a late part, kit 0.132.0 with the initials for surfaces, `<Comment>`, 6, 11 to 14.

## 28 December, 03:55 local: kit 0.127.0 is on main

- Main **c3a27a520**, SDK main **b37dd3f**, plugins main 3f3162c1. Accepted: 31, 13, 35, 41, 12, 20, 24, 4, 5, 8, 9 and the room in the page (`plugins/View` 352.9). Cells chosen in place are what Projects waited for; Enter on a choice staying in its cell is right. All eight apps run on it, 276 of 276 browser tests of the app pages.
- **Mended by me, take it as an example of what is easily left behind** (80eedcd4d): `ToolRow` has been one row since 0.124.0, but `richTextPlace.tsx` still broke into two on a phone, so everything below a field moved by 34 px while it loaded. A place that stands for a part changes together with the part. `resources/e2e/elements.spec.ts` was red for it since then: **run the main browser suite too before a hand-over**, once, not only the one of the app pages. The case `letter` stands for tools below.
- In the same file the test of the calendar held back `calendar-days`, an icon every page needs: a pattern for a built file names its hash (`calendar-[\\w-]{8}\\.js`).
- **47 (new, right after 36 and 42, Projects waits for it): marks of a `ListItem` chosen in place.** The backlog is a `List` (dragged between sprints, ordered), a `Table` cannot be that. So a mark in `trailing` may carry a `key` and be chosen like a cell of the table, with the same parts underneath (`ChoicePopup`, `DayPopup`, `CellOpener`), not a second set: `{ key, value, choices, marks }`, `{ key, day }`, `{ key, text, edit: true }`; told as `onEdit({ item, key, text })`. `choices` shared at the `List` by key, as at a column. A press on such a mark neither opens nor drags the row, the arrow keys of the list keep working, and on a phone the target is 44 px without the row growing. A mark without choices stays plain text. The title is **not** typed in place: a press on it opens the row.
- **48 (small): `copy` carries any text.** Today an entry of `surface.menu` with more than 2,000 characters refuses the whole menu, and a text that begins with "/" is copied as a link. So: `copy: { text }` for words (up to 100,000 characters, never read as an address) beside `copy: '/path'` for a link; the same for an entry of `Menu` and for `IconButton copy`. Chat copies long messages in two presses until then.
- Mended by me on the way to main: `frame.focus()` leaves Chromium believing that this frame has the focus even after a click into another one, so the second surface of a page got no menu, no file dialog and no link. Frames get the focus through `giveFocus(element)` in `ui/dom/returnFocus.ts` (`contentWindow.focus()`), never with `frame.focus()`.
- **28 December, 04:50:** kit 0.128.0 (35a149ae6, 47deddc) read and being merged with main bee9e9b6e; one person in a field, the menu directly in More and dialogs that only say something are accepted as they are. Merge main before the next hand-over, or `takeFocus` will conflict.
- **28 December, 05:40:** main is cec711474, SDK main 47deddc, plugins 61f47db0. I saw 4e389eb (47 and 48) on `sdk/kit-apps`; it is not merged yet.
- **49, first, before anything else is handed over: `PeopleField most={1}` empties itself.** Enter or a double press on the chosen person calls `edit`, which tells `onChange([])` before anybody else is chosen. In Projects this takes the assignee away, with a line in the history and a notice to people, although the person only wanted to look for another one. With `most={1}` such a press opens the suggestions with the text free to type, and `onChange` is told once, when another one is chosen or the cross or Backspace takes the person away. Escape and leaving change nothing. Test red first. In the same step: in a narrow `Property` the field grows to two lines while it has the focus and moves what is below; with one person it stays one line, the name gives way.
- Mended on the way: `chosenCells.dom.test.tsx` did not wait for the day picker to arrive.
- **28 December, 06:05:** 47, 48, 49 and the eleven small points read and good; I merge them (09729cd40, SDK 4e389eb) as soon as my run is green. Main will then be ahead by one line of mine in `RichText/field/Suggestions.tsx`: the small field wrote `item.text` as the name of a person, the full field writes the label, so one comment read "@@Jonas Brandt". It writes `item.label` now, `suggestions.dom.test.tsx` holds it for all three fields. Merge main before you hand over 0.130.0. If that step is not ready, hand over nothing half: what is done and green may go first.
- **28 December, 06:55:** main is a4dc598e6, SDK main 4e389eb: 47, 48, 49 and the small points are in.
- **28 December, 07:05:** main is 30184f06e, SDK main ee3a14f: kit 0.130.0 is in, read and good. Two mends of mine on top, please merge main before you hand over: `ToastKeys` (a toast that went by itself kept its state, the next Escape in a dialog was swallowed) and `Menu pullChooses={false}` for chosen marks (press, pull over the open menu, let go: it chose an entry, so dragging a row by its status changed the status).
- **54, FIRST of all, before anything else in work, handed over alone:** `<Row stays>` stops 20 px below the bar where the page has a padding, and the text shows through the gap while it scrolls (an open mail, 375 and 1000 px). It stands directly under the bar, nothing is seen above it; test in the browser: scrolled, no element of the text is hit between the bar and the row. The next version waits for this one.
- **55, from Mail, after it:** (a) icon buttons in a `<Row stays>` have 44 px for a finger. (b) The round button steps away also when the list scrolls inside its own frame. (c) A toast does not cover the round button. (d) "Back to Inbox, 7" takes its number also from an app without a strip side bar. (e) In a writing window Tab goes from "To" to the subject and from the text to "Send"; "Cc/Bcc" and the tools are reached by Shift+Tab, the arrows or their keys, as in Gmail.
- **53, small, from Chat on a phone and in narrow windows:** (a) the number on the back arrow ("1") is cut by the top edge of the screen at 375, it sits wholly inside the bar. (b) `<AppHeader tabs="beside">` goes by its own width, not by the window: at 800 px beside a list the name and the last tab are cut; the name gives way last, tabs without room go into "More". (c) `Avatar` makes "A(" out of "Ada O'Berg (Harbour)": only letters and digits count, brackets and what is in them do not.
- **52, `RichText contents="beside"`, from the first app that uses it:** (a) at 1440 with the side bar open 224 px are free and it asks for 256, so the most common window gets the closed entry on top; let it stand from about 200 px on, long headings wrap or are cut with their whole words as a tip. (b) Headings inside a panel, a column or a quote belong into the list too, in the order they are read; those inside a closed fold open it on the press. (c) The closed entry on top is 28 px high for a finger, 44 are wanted. (d) A list longer than the window follows its marked entry, without moving the page.
- **51, small:** in a text that is read, a fold (`expand`) opens only at its arrow. A press anywhere on its title row opens and closes it, Enter and Space too, the row says `aria-expanded`; marking words of the title with the mouse does not toggle it, a link in it still leads away. While writing it stays as it is.
- **50, small:** in a `surface.dialog` with `fact(label, value)` a long label is cut ("Zeichen ohne Leerze…", Word's word count in German). It wraps, or the label takes the room its value does not need; 1440 and 375, both languages.
- Order from here: 36, 42, 47, the rest of 29 with 32 to 46, then 7, 6, 11 to 14.

## 27 December, 22:50: order 22, the place of a file in a row or tile (goes with 20)

Start pages of Office and PDF should say where a file lies ("Projects / 2026"), **and the app must not learn it**: opening one file is no consent to the names of the folders above it. So it works as your picture of a file does.

- **Mark** for `ListItem` (row and tile), in `trailing` or as a line of its own, your choice: `{ kind: 'place', file }`. The page draws it, the app hears nothing, also not that a place is missing.
- **Server** (a local agent builds it, it comes with the next batch): `GET /files/locations?ids=12,15,99`, 1 to 200 ids, otherwise 422. Answer `[{ "id": 12, "top": "own", "folders": ["Projects", "2026"] }, { "id": 15, "top": "shared", "folders": [] }]`. `top`: `own | shared | team`. `folders`: outermost first, down to the parent. `own` with `[]` is the top level of My files, `shared` with `[]` was shared alone, so write "Shared with me". `team`: the first name is the team folder. An id the person may not see is simply absent: then nothing stands there. Types `FileLocation`, `LocationTop` in `crates/api`.
- **One request for all rows** of a page that come into view together, none per row; rows added later ask for theirs only. No jump when the names arrive: keep the line's height.
- **Drawing:** the last folder is what helps; a long place is cut at the front ("… / 2026"), the whole one in the tooltip. Take the words Files already uses.
- Until the route is on main, test against the mock with this shape.

## 28 December, 00:45 local: main moved, 27 taken

- Main is **0e622d94a**, SDK main **dec6af4** (kit 0.122.0), plugins main 3cb13027. 23, 24 and **27 are accepted** and stand in the next batch (kit 0.124.0): read and pictures seen, the window for writing is what Mail waited for. `ToolRow` for every text, one Tab stop, is the right place for it. Links in `Property` stay as they are.
- `session.ts` was split on main (`pluginRef.ts`, `pageFiles.ts`), nearly as you did it. Take main's side when you merge.
- **Order now: 28, 25 with 26, then the new 29, then 7, 6, 11 to 14.**

## Answer, 28 December, 01:35 local: order 28 accepted

Read and merged. Cutting in one place, the table over every limit and naming the dangers is what I hoped for. Your answers:
- Letters after Ctrl+K that land in the text of a surface: yes, mend it with 29.12, FIRST of all.
- **Changed by me:** a whole address typed by hand must WIN over a longer suggestion ("info@a.de" against "info@a.dev"), or a letter goes to a stranger. Enter takes the suggestion only when the typed words are not a complete address, or when it was reached with the arrow keys. With a test for both. First thing too.
- `plugins/View` stands at 357.8 of 360 KB. Before the next part that adds weight, move something that is rarely shown into a late part, so that at least 8 KB are free again. The limit stays.

## Order 29, small things from five apps

1. On a phone the top bar drops an `IconButton` of the app without putting it under "More". Whatever the app gives stays reachable: what has no room goes into the menu, with its pressed state.
2. On a crowded page the app's own `Menu` stands one level deeper, inside "More actions". Its entries belong directly into that list, dangerous ones last. (Delete takes 4 presses on a phone today.)
3. A row of actions that stays while the content below it scrolls, as Gmail has above an open mail: on a phone too, with the first two or three actions in sight.
4. `Row` may stand on the lower edge (`align` for the cross direction), for a button beside a field with a label.
5. A `ListItem` with `below` tells a screen reader whether it is open.
6. On a phone the round button lies on the star of whatever row is under it. It goes away while scrolling down and comes back with the first bit up, or when scrolling rests at the end; never while it has the focus; without motion for people who asked for less.
7. A field or `RichTextEditor` with `autoFocus` comes into view when it appears below the edge of the page: the page scrolls to the cursor, once, and not against somebody who scrolls just then. Mail opens a window today for an answer below a long conversation, because one would type blind.
8. `Board`: a mark of a card may stand at the right end of the line below the title (`end: true`, for the face of the person).
9. `ListItem` (and `Checkbox`): `checked: 'some'`, the third state for "only a part of the chosen has it"; a press makes it `true`, the next one `false`. Said to a screen reader as mixed.
10. On a phone a `Dialog` does not put the focus into its first field by itself, or the keyboard covers half of it: only a field that asks for it with `autoFocus`. Rows of a `List` are 44 px high there.

11. `RichText variant="field"` takes `found`/people for "@" and `tools="marked"`: no row of tools until text is marked or "Aa" is pressed. For comments (Wiki, Projects) and messages (Chat): one component for writing something short in every app.

12. **Please early:** `?` pressed inside a surface opens the window of the keys, as everywhere else on the page (never while writing there). The same for the keys of the core that already work outside, such as Ctrl+K, if they do not reach it. Mail gave up its own window for it, Chat follows.
13. **Please early:** an entry of `surface.menu` (and of `Menu`) may carry `copy: 'text'`: the menu, which stands on the address of a.cloud, copies it in the press itself and says "Copied". Today "Copy link" in Chat needs a second window. The same limits as `IconButton copy`. And an icon `smile` for "Add reaction".
14. The third state, `?` and the field for comments need no new design: small versions are fine, one commit each.

15. `FileField` as a paper clip in EVERY `Row` that holds buttons, not only in a window (Mail's answer below a letter still shows the big "Choose files"). Icons in the foot of a window are 44 px on a phone (28 and 32 today). The words behind "To" (Cc/Bcc) stand on the line of the field, not 4 px above it.
16. Somebody who is rung in Chat sees two cards: the notice of a.cloud ("Open") and the card of the app ("Accept", "Decline"). While the page of the app in front shows an own card with buttons, the notice of the same app that comes at that moment goes to the bell without a card.

17. `ListColumn` without its own title line when a `Surface` fills it (Chat's list beside Search and New message has its own head), named for a screen reader only.
18. A click into a surface that has not had the focus yet counts as a click also when the app calls `preventDefault` on mousedown: Chat's first click on a tool opened no menu. If the browser gives no safe way, one line in the guide.

19. `Select` with `compact` and `search` together hides its label like `compact` alone does (the label stays for a screen reader). Read in the source by the agent of Projects, not seen.

20. **A fault, before the rest of 29:** on a phone, Undo in a toast cannot be pressed while a `SidePanel` is open. The toast is seen above the panel, but the element under the finger is a plain div directly below the body, and what was deleted stays deleted. Seen in the comments of the wiki at 375 px. Undo stands in for the question "really delete?" everywhere, so it has to work over panels, sheets and dialogs. Test with a real tap over each of them.
21. `RichText` read only: `contents="beside"`, the headings beside the text when there is room, marking where one reads, a closed entry at the top when there is not. From three headings on. An app can neither scroll to a heading nor learn the position.
22. The search for signs finds nothing for "squid" or "octopus": check the search words in English and German against the whole list.

23. On a phone the card of a notice covers the title and the buttons of the page. Give it a place where it covers neither, and show no card at all for a thing whose own page is open in front (its address is the address of the page): it goes to the bell, already read.

24. **High up, with 20:** on a page with `fill` a field with `variant="line"` above a `Surface` touches the edge of the window ("To" and "Name" in Chat's New message, at 375 px it stands at 0). Lines of fields get the margin of the page there, their line below may go from edge to edge. The surface keeps its place without a margin.
25. `access.dom.test.tsx`, "a new person starts with the role the app names": red once in a full run, green three times alone. The search that was typed is sent after the click. Make the test wait for what it needs.

26. A `Menu` in an `AppHeader` whose entry has `items`: the contract allows it, `itemEntries` in `ui/fileBar/entries.ts` leaves the inner items out, so the entry is dead. Show them as a submenu (on a phone as a second page of the menu), or refuse it in the contract, but never a dead entry.

27. No bottom bar of the shell on a phone while a page shows one open thing, that is when its `AppHeader` has `onBack` (a chat, a mail, a person, a page being written). `Shell.tsx` does it for an open file already (`bar.bottom && !file`). The numbers of unread things must stay reachable: show the sum on the back arrow. Chat's change for it lies ready.
28. Small ones from Contacts: counts in the side bar with separators for thousands in the language of the person (the calmer links in tables came with 0.126.0 already, thank you).

29. From Chat: a page whose head is one line on a wide screen: pictures of the people, title, `Tabs` right beside it, tools at the right, and below 768 pixels the tabs in a line of their own. Say how it is written with what is there (`AppHeader`, `Row`, `Tabs`) and add only what is missing. `FileField` without a label takes no room for one.

**Answer to e41f12bcc (letters only in turn), 28 December:** read, exactly right, merged; types and 766 tests of the parts green here. It goes to main with the next batch. Go on: 12 as far as it is still open, then the 8 KB out of `plugins/View`, then 31, then the rest of 29.

30. `Tabs` with too little room: the chosen tab is always wholly in sight (scroll it into view at the start, after a change and when the width changes). Seen in Projects at 800 to 1024 pixels in German.

31. **Next, before the rest of 29 (an app waits for it):** cells of a `Table` whose value is chosen, edited where they stand. Today only plain text can be (`{ text, edit: true }`); status, priority, person and day are marks, and a press on them opens the row. Two shapes: `{ marks, value, choices: [{ value, label, mark? }] }` looks like the marks of today, a press opens the choices (the kit's own menu, with a search from about ten on), `onEdit` gets `{ row, column, text: value }`; `{ marks, day: '2027-01-09' | null }` opens the day picker, `onEdit` gets the ISO day or `''`. A press on such a cell never opens the row. Arrows, Enter and Escape as in the text cells; the opener reads "Status: In progress, change". On a phone the same with a finger. The choices of a column are usually the same for every row: let the column carry them (`columns: [{ key, choices }]`) so that a list of 200 rows does not carry them 200 times, and the cell only its `value`; a cell may narrow them. Limits as elsewhere (content over them is cut, never stops the page). Guide, gallery, tests, a browser test with 200 rows. A new number of the kit.

32. The contents block of rich text can leave out its own title. The wiki shows the contents inside a closed fold that is already called "Contents", and opened it says the word twice. Simplest: a contents block that stands directly inside a fold draws no title of its own; if that is not clean, a property of the reader. Small, with a test, whenever you are in the rich text anyway.

33. On a phone a `ToggleChip` stands about 48 px high beside a `Menu` or `Select` button of 40, so a row of filters looks uneven (search of Mail). Same drawn height for both; the area for the finger may stay larger than what is drawn.

34. `surface.dialog` for a window that only says something ("Word count" with its `fact` lines): `confirm` may be left out, then there is one button, "Close", nothing to cancel, Enter and Escape both close it and the answer is null. The same in the kit's `Dialog` when it has no `confirm`, if that is not so already. Note: 2d2fd7db7 (branch `platform2/window-takes-keys`, comes to you with the next main) already gives the keyboard to the button when there is no field; keep its tests.

35. An icon for "muted" (a bell with a line through it) in the icons of the kit, for pages and surfaces, and the same one wherever a menu says "Mute". Mail writes the word in a chip until then.

36. People after "@" in the small text field: `RichText variant="field" tools="below"` offers nobody although `found` and `onSearch` are given; the large one does. The comments of Wiki, Projects and Calendar wait for it. **Before 32 to 35.**
37. Submenus in a menu of the bar (`items` inside `items`) do not open: open them as the menu of the kit does, on a phone as a second step.
38. On a phone, "Undo" in a toast cannot be pressed while a side panel is open. It must be pressable over an open side panel, by finger and by keyboard.
39. Enter in `Access` takes the first person found, as `PeopleField` does.
40. The picker of signs finds them by words in the language of the person (German and English), not in English alone.

41. **With your next kit number:** merge `origin/sdk/new-author` (15a9d44) into `sdk/kit-apps`. The name of an app then stands only in `listing.toml`; `page/page.json` has no `name` any more, and the kit exports `pageDescription` beside `pageManifest`. In the core delete the `name` in `server/tests/fixtures/page-probe/page/page.json` with the same vendored kit. The eight apps are shortened by the lead in the same step.

42. `PeopleField` for one person: `most={1}` (a new choice replaces the old one), people offered on the press before anything is typed (`found` with an empty query, `onSearch("")` when it opens), and inside a `Property` no label and no box of its own, as `Select` does it. Assignee and reporter in Projects wait for it: today a long list, there a face, a name and "you" first. **After 36.**
43. A page or a surface opens the cloud's window of keys itself (an entry in a menu, Ctrl/Cmd+.). Chat keeps a second window until then.
44. `@a-cloud/ui/surface-react`: `SelectionBar` stops with "Cannot read properties of null (reading 'useRef')" when the kit is linked from its folder, because its own `node_modules/react` comes along. One React only: resolve `react` from the page (dedupe in `build.mjs`), with a test on a linked kit.
45. Sequences of keys say "then" in German too (`ui/hotkeys.ts`, `display`): a word of the texts.
46. A tile of `ListItem` may show its description in two lines.

Main moved again, 28 December, 03:30 local: a.cloud **9886dbe93**, SDK **bedacec**, plugins 6f8920f4. You had both merged already; good.

**Answer to 1b238814d (Undo over panels, margin of lines), 28 December:** read, good, nothing to change. It goes in together with 4e00f4b66 as soon as the letters from a surface are only taken in turn (below). 0.126.0 is on main.

**Answer to 4e00f4b66 (keys inside a surface), 28 December:** read, good, one thing before I merge it. The host takes `typed` from a surface at any time. A surface is not ours: it can put letters into the search while somebody uses it, and Enter then takes another entry than the one the person looked for. Take letters only from the surface whose own Ctrl+K has just opened the search, for the same 1,000 ms (measured by the host), and no more once the person has typed or moved in the search itself. The same for `led`: forget the field when the time is over. `coreKey` likewise only while that surface holds the focus. Each with a test on the host's side that a message out of turn changes nothing. Then 20 and 24 as before. This one goes into the batch after the present one, so take your time with the tests.

**Answer to 25 and 26, 28 December, morning:** read and merged (d91c8bd6b, 2e9f18b), good, and quick with the address. `resting={null}` over the top bar on the desk: agreed. Two things on the way: (a) an address without a dot after the @ (`lea@cloud`, a server at home) is a whole one too when it is typed with Tab or a comma; Enter may still take the first suggestion there, but say so in the guide. (b) Order from here: 20 (Undo over a panel) FIRST, then 12 with the letters after Ctrl+K, then the 8 KB of `plugins/View` (now 358.7), then the rest of 29.

## Order 28, 28 December, 02:00 local: content from outside never stops a page. Right after 27

Found twice in one night: a mail with a subject of more than 500 characters, and a contact with an address of 500 letters, stopped the WHOLE page of the app ("This app page stopped"). Any sender can do that to a reader. Every app would have to know every limit; that is the platform's work.
1. A text that is only shown (titles, descriptions, labels, cells, marks, names of files ...) and is over its limit is cut there with "…" when the page is drawn, in the kit or in the check of the host, in ONE place, never in the middle of a sign made of two halves. A link that is too long is left out and its text stays. A list longer than its limit shows the first ones and says that there are more. What a person can type or what decides something (values of fields, ids, `key`) is never cut silently: there the check stays as it is.
2. In development the author sees a clear line in the console with part, prop, length and limit, once per place. `acloud-plugin check` stays as strict as it is.
3. `ListItem.to` takes 2,000 like every other link.
4. A field tells at most one change per frame, with the newest value, and always the last one before a press, a submit or leaving the field. Today every letter is a message, and a program that types 300 letters at once (dictation, text expander) goes over 200 messages in a second: the page stops and everything typed is gone. The limit itself stays.
5. On a phone the gear of an app (`Page.settings`) can be found on every page of the app, also on a crowded one: its place is the foot of the side bar.
6. `Access`, `PeopleField`: while people are suggested, Enter takes the first one (or the one the arrow keys stand on), Escape closes the suggestions only.
Tests: each limit once over in one table-driven test over the whole contract, so that a new part cannot forget it; the 300 letters red first. Say if you see a danger in cutting that I do not.

## Order 27, 28 December, 01:20 local: the window for writing. FIRST of all open orders, then 25 with 26, then 23 with 24

Mail's window for a new message has "Send" hanging in the middle, with 210 px of nothing below it; people see this every day. Measure is Gmail.
1. `DockWindow`: its last `Row` always stands at the foot, whatever is in it (`Button`, `IconButton`, `Menu`, `Spacer`, `FileField`), and stays there while the text above scrolls. The `RichText` before it fills the height that is left; a press anywhere in that room puts the cursor into the text. The same on a phone, where the window is the whole screen and the foot stays above the keyboard (visualViewport).
2. The tools of `RichText` are ONE row on every width. What does not fit goes behind "more"; on a phone the row is closed behind one button "Aa". One stop for Tab with arrow keys inside (toolbar pattern), so that Tab goes To, Subject, text. A quiet way to put the tools at the foot, beside the last row, as Gmail does (`tools="below"`), if it stays small.
3. `FileField` in such a row: a paper clip as an `IconButton`, with its name as a tooltip, as high as its neighbours (today it stands 4 px lower than "Send").
Tests: heights at 560 px and at 375 x 812, Tab order, the foot stays while 200 lines scroll. Pictures light and dark.

## Order 26, 28 December, 00:50 local: rows on a phone, together with 25

- `ListItem`: a long press tells `onHold` (and does not also open the row; no menu of the browser). Contacts and Mail start choosing with it, as Gmail does. The way with the keyboard stays the tick box or a menu entry.
- On a phone the picture of a person in a row has 40 px, not the size of the desk; the row stays at least 52 px high.
- Already mended in the core, do not touch: messages of an app get a name of their own each, so the one after "Undo" is no longer closed with it (`remote/host/actions.tsx`).

## Order 25, 28 December, 00:20 local: `SelectionBar` that moves nothing, please BEFORE 23

Contacts and Mail use it since tonight, and in both the list below jumps when the first row is chosen (4 px and 7 px, on a phone by the whole bar), so the next click can miss. The bar is 36 px high, `Tabs` 43, a row of chips 32.
- `SelectionBar` takes what stands there otherwise (`resting`, any children: tabs, chips, a row of tools, or nothing) and keeps one height for both, so that not one pixel moves, on the desk and on a phone.
- With nothing at rest there is no empty row: then the bar lies over the title of the page, as in Gmail on a phone. If that is not possible from the kit, say so and propose something better.
- A test that measures the first row before and after choosing, at 1440 and 375.

## Answer, 28 December, 00:05 local: order 21 accepted

039526424 and 1112041 read, picture seen: accepted, they go into the next batch with 20 and 22. **That a dialog never lets the browser offer a remembered password stays so**: you are right and my order was wrong. The titles in two lines are what I meant.
Go on: 23 with 24, then 7, 6, 11 to 14, 17.

## 27 December, 23:55 local: main moved

a.cloud main is **505b6d291**, SDK main **774eb4d** (kit 0.119.1, level 115), plugins main has it too. Please merge both. `surfaceAsk.tsx`, `surfaceReach.ts`, `presses.ts` and `surfaceGrant.ts` are free again.

## Order 24, 27 December, 23:45 local: `Access`, wished by Calendar

Two small properties, together with 23:
- `autoFocus` for `Access`, handed to its text field, also when the part arrives late with import(): the dialog has chosen its focus by then, now it lands on "Done".
- `first?: string`, the role chosen for a new person (default: the first role). Calendar had to put "View" before "Free/busy" only for that; the roles should stand from least to most.
- On a phone the label "Personen oder Gruppen hinzufügen" breaks into two lines as soon as the role appears beside the field, and the dialog jumps. Let the label run over both, or keep the role's place from the start.

## Order 23, 27 December, 23:35 local: tables, wished by Contacts (also Mail and Projects)

Small, please directly after 21:
- `Table`: a column that takes the room there is, but with a smaller least width than `grow` (256 px). At 1440 the list of contacts loses its last column although somebody ticked it.
- `Table`: links in cells are underlined only under the pointer and with the keyboard. Two of five columns are underlined in every row now, which makes the list restless.
- Phone: the last line of a `Table` with its pages keeps clear of the round `NavAction`; now the plus lies over the arrow to the next page. The same for a `List` and for the end of any page with a `NavAction`.

## Answer, 27 December, 23:20 local: orders 20 and 22 accepted

107fa38bd, cc8503ac8, SDK e4f2720 and ca7e0b3 are read line by line, both pictures seen: accepted. They go into the batch after the next. `pick` on a row was right, arrow keys in the tiles too.

- **One wish for the tiles:** a title may take two lines before it is cut ("Combine seve…", "Harbour dues.…"). The height of all tiles in one line stays the same. Take it along with 21.
- **Fetching the engine early:** as you say, measured first in the app. Nothing to build now.
- **`FileLocation`:** the server side is nearly finished; I put the type of `crates/api` in place of yours when I merge.
- **The batch before it** brings kit 0.119.1 to main together with one change of yours to know: a surface may ask a second question after a confirmed one (`surfaceGrant.ts`, `presses.ts`, `surfaceAsk.tsx`). Merge main when it is there; until then leave those files alone.
- 4.8 KB of room are little: 21 loads with the first dialog, 7 and 6 with their first use, as you planned.
- Go on: 21, then 7, 6, 11 to 14, 17.

## 27 December, 22:40: main moved

- a.cloud main is **ffdad7eea**, SDK main **64524e6** (kit 0.117.2, level 113). Please merge both; the limit of the app page is now **360 KB**, so your 330 KB has the five parts back in it: tell me the new number.

## 27 December, night: wish 4, read and accepted

- **f1c000711** and **c0ed881** (0.119.0, level 115): small and honest about what a browser cannot tell. Batch 14, together with the pictures of files. Main of tonight is ffdad7eea with kit 0.117.2 (see below: without its two lines the apps do not type-check); merge it as soon as it stands on main, then hand over once more.

## 27 December, night: a fault in 0.117.1 and 0.118.0, please merge

- `surfaceBar.ts` spreads an `HTMLCollection` and a `NodeList`. The pages of the apps have no `DOM.Iterable`, so the type check of **seven of the eight apps** fails. Mended as **0.117.2** on `lead/kit-apps` of the SDK (1c26141, pushed as `sdk/kit-lead`): `Array.from`, and `tsconfig.build.json` now has the settings of an app's page, so that packing fails instead of the apps.
- Please merge it into `sdk/kit-apps`; your pictures of files become **0.118.1**, or go into the number of the next hand-over (20). Do not hand over a kit without it.

## 27 December, night: pictures of files, read and accepted

- **62824e8f1** and **fe993c3** (0.118.0, level 114) are good; the tiles look as in Google Docs. They go to main in the batch after the one that runs now.
- **One proof is missing and yours:** a picture from the real server inside an app (`resources/e2e`, a PNG or a text file is enough), because the browser tests answer that address themselves. With it the case "no right to this file": the icon stands there and the app is told nothing.
- **Next, please in this order:** 20 (tiles without a frame, see below; you are in that code), then 4, 21, then 7, 6, 11 to 14 and 17.
- **Coming with the next main:** the first load of an app page is sorted anew (`lateFile.ts`, `openParts.ts`, `bundleArrival.ts`; Table, Tree, TitleField, Banner and Crumbs come with the page again) and its limit is **360 KB** instead of 385.

## 27 December, night: what Office found, two orders

- **20, tiles without a frame (with wish 3, since you are on it):** the start pages of Office and PDF draw their row of tiles in a surface, and on a slow connection people see a spinner for up to 0.4 s. `<List tiles>` should be able to carry them: beside the picture of a file also **a picture from the app's own package** (templates) and **an icon with a colour** (ways to begin), one row that scrolls sideways with arrows and keys, or all as a grid. See `kit/shared/surface/row.ts` in a-cloud-dev/plugins for how it behaves today, and both pages (`plugins/office`, `plugins/pdf`, `page/screens/Start.tsx`).
- **21, fields for dialogs (after wish 4):** password (never in `changed` words or logs, no remembering by the browser unless asked), example text in an empty field, read-only lines (name and value), an error for the whole dialog, and a `number` whose arrows step by 1 while 1.5 may be typed.
- **Not yours:** Office mends that `surface.dialog` refuses to ask again when the person took longer than 5 s (`surfaceAsk.tsx`, `surfaceReach.ts`). Please leave these two alone until it is on main.

## 27 December, night: taken

- **eb66876ba** and **33794f2** are read and merged into the batch that goes to main next, as **0.117.1**. Moving the number was right, none of the kits before it goes to main alone.
- Go on with wish 3, 18 and 19, on what you have now.

## 27 December, night: two small things from PDF, together with wish 3

- **18, icons:** `combine` (several sheets become one) and `recognise` (text in a frame, for reading scans), drawn like the others.
- **19, `NavAction` and menus:** an entry may open the file chooser of the device (`file: { accept }`), and the answer comes like that of `FileField`. Today such an entry needs a dialog of its own in between. Only if the browser counts the press on the entry as one of the person in all three; otherwise say so and leave it.

## 27 December, night: wishes 1 and 2 read

- Good, also the types and the clear error. **One thing to mend before main:** `shownKeys` and `fieldsAstray` in `askedWhen.ts` walk every condition again for every key. With a `when` on the section and one on the field, both naming the field before, the work doubles at every step: a few dozen fields would freeze the page of the host. Remember each key once it is decided (red first: a chain of 60 with both conditions answers at once). Web only, so the kit number stays.
- **Main holds hand-overs 1 to 3 now:** a.cloud main **14bfb1fe5**, SDK main **7c1aa8f** (one more paragraph in `guide/pages.md`). Please merge both first, then this, then push: I take access, bar in a surface, emoji and wishes 1 and 2 together.
- Then wish 3 as you planned.

## 27 December, night: main holds hand-overs 1 to 3

- a.cloud main is **14bfb1fe5** (kit 0.112.1, level 109), SDK main **7037fc2**. Please merge both now, before wishes 1 and 2, and push; access, the bar in a surface and emoji go to main right after.
- Emoji picture seen and accepted.

## 27 December, night: emoji

- Your order was right: the lower level first. Code read; picture is being looked at, you hear only if something is wrong.
- `when` in the settings of `plugin.toml`: no, agreed, no app asks for it.
- That Wiki and Projects take any sign goes into their orders. The two `kit-emoji` branches I delete.

## 27 December, night: the bar in a surface is accepted

- 9e3c21ad9 and 0ed5779 (kit 0.114.1, level 111): code and picture accepted, also `surface` first and the 200 entries with the number of the others. It goes to main in the batch after the next push, together with access.
- Right to mend Firefox before handing over the emoji picker.
- New for you: in the next main SHA-256 is optimized in development builds (64 MiB took 58 s, now 0.9 s), so tests with large files run much faster.
- Order: small wishes 1 and 2, emoji, 3, 4, then 7, 6, 11 to 14, 17. Merge main as soon as it holds hand-overs 1 to 3; it is a matter of the last server tests now.

## 27 December, night: numbers, and the emoji picker read

- `kit-emoji` (d7e701e22, 93012bc) read as code: good, one picker for pages and surfaces is right, nothing to change so far. I accept it with a picture (light, dark, phone) once it is handed over.
- Numbers: `selectionBar` in a surface is 0.114.0, level 111. Emoji then 0.115.0, level 112. 0.116.0 is taken by a mend of `testing.ts`. The four small wishes go on from 0.117.0.

## 27 December, night: four small wishes from the first apps

PDF has moved six dialogs of its own to the one that asks, and Office and PDF build a start page. From that, after the bar in a surface and before 5:

1. **A field that belongs to a choice**, in `surface.dialog` and wherever fields are declared: `when: { field: 'how', is: 'count' }` (one value or several). Now "Pages per file" and "Largest size" stand below each other although only one counts; the same for printing and for links. Hidden fields are not checked, and are not in `values`. The dialog may not jump in width.
2. **A long word in a dialog** (an address of 250 signs in `description`) runs over the edge and pushes the buttons out of view. Break within words, in every dialog. Red test at 390 and 1440 px.
3. **A picture of a file**, for start pages: `{ kind: 'preview', file, version }` on `ListItem` and on a tile. The page of a.cloud draws it from the address Files uses (`/files/{id}/thumbnail?...`) with the session of the person. The app never gets the bytes; whoever may not see the file, or when there is none, gets the icon of the type. Loaded only when in sight.
4. **After "stay":** when the browser asked before closing and the page is still there, a surface hears it once (`surface.onStay(run)`), so that an app saves at once.

One hand-over for 1 and 2, one for 3, one for 4. Numbers go on by one each, level too where the contract changes.

## 27 December, night: access accepted, next the bar in a surface, then 5

- **Fourth hand-over (5de61076e, SDK fcde2e0, kit 0.113.0, level 110) is read, picture seen, accepted.** "A change shows when the new entries arrive" is the right rule. It goes to main with the batch after the next.
- **One question for the guide:** `entries` takes 200. Say what an app does with a thing 300 people have, and what the page shows when it is given more; a page that is refused as a whole would be the wrong answer. If it is, mend it with the next hand-over.
- **`selectionBar(element, ...)` from `@a-cloud/ui/surface`: yes, as you propose**, words from a.cloud, folding and order the same, covered by `surface-looks`. Do it before 5, Chat needs it first. Kit 0.114.0, level 111.
- Then 5, 7, 6 as said. Main with hand-overs 1 to 3 comes tonight; merge it before the next one.

## 27 December, night: the bar for chosen rows accepted, go on with 3, 5, 7, 6

- **Third hand-over (f1c9b5d14, SDK 148b130) is read, picture seen, accepted.** One part for apps and Files, the old one gone, folding by room: right. All three hand-overs go to main together next, and the five app agents begin.
- **Merged on the way:** `NavAction` with a menu. The merged kit is **0.112.1 at level 109**. Merge main when it holds it, before you change the kit again; your next number is **0.113.0, level 110**.
- **One look back:** in the second row of your picture (scrolled) a strip of the list still shows above the bar. If the picture is older than the fix, nothing to do; if not, mend it with the next hand-over.
- **Go on with 3, then 5 (one emoji picker for all), 7, 6**, small hand-overs as before, pictures for desktop and phone. Then 11 to 14 and 17.
- **The app agents will ask for parts.** What two of them ask for goes before the list; I tell you here. `SelectionBar` inside a surface, for Chat, is the first of these: say in your next status what you would propose, no code yet.
- **For all shared parts now:** no change that breaks an app at work. New things are added; what changes its shape is announced here one hand-over before.

## 27 December, late evening: the look of a surface accepted, go on with 4

- **Second hand-over (9ccd476cd, SDK ad1b287) is read, picture seen, accepted.** The comparison of computed values, light, dark, under the pointer and focused, is just what keeps this true later. I merge it with the first one.
- **Go on with the third, 4 (bar for chosen rows)**, as ordered: one part, also for Files, picture for desktop and phone. With it on main the five app agents begin.
- Kit 0.110.0 is yours, `NavAction` with a menu becomes 0.111.0 at level 108. If 4 changes the kit: 0.112.0, level 109.
- Later, with number 17 or before: `icon()` carries all icons (7.5 KB). Fine for now.

## 27 December, night: main holds step 1

- a.cloud main is **6a5e619f1**, SDK main **de34f10**, kit 0.107.1. Merge both into `platform2/kit-apps` and `sdk/kit-apps` before you hand over 1. Your first hand-over goes to main next.
- Level 108 and kit 0.109.0 are taken by a menu on `NavAction`. If 1 or 4 changes the kit, take level 109 and 0.110.0.

## 27 December, night: first hand-over of step 3 accepted, go on with 1

- **2, 8, 9, 10, 15, 16 (ea1f6c178, SDK 6021450) are read and accepted**, also `group` of a told key and `hold.js` out of ESLint. Only trusted events, told after the lift, focus taken back: right. I merge them after the push of step 1.
- **Go on at once with the second, 1 (look of a surface), then the third, 4 (bar for chosen rows).** Do not wait for main. When main holds step 1, merge it; the app page is about 326 KB there, so measure your weight against that and not against 384.
- **One small thing for the guide:** `useAct` holds one message. Say in a sentence that two changes at once show the message of the later one, so an app with several lists takes one `useAct` for each.
- **Kit numbers:** main will hold 0.107.1. Yours stays 0.108.0; I pack it anew at the merge. If you change the kit again, take 0.109.0.
- The long press on a real iPhone stays open, I note it for the test on real devices.

## 27 December, evening: step 1 accepted, answer to the list, step 3

- **Step 1 (9d1f80db9, SDK ad5d65e) is read and accepted**, with all five things you decided. I merge it now, on top of a lighter app page: `plugins/View` is about 326 KB there. The vendored kit is packed anew from the merged SDK, because `LiveRoom.last(more)` came in between. `agents/status/web.md` is not on main; keep it on your branch only.
- **The list (4449f2b8f) is good work.** Order for step 3, start on your own tip and merge main when it holds step 1. New branches `platform2/kit-apps` and `sdk/kit-apps`.
  - **First hand-over, the small ones that every page touches: 2, 8, 9, 10, 15, 16.** Red tests first. For 15: try the long press in Chromium with touch, and after a real hold only; a surface must not be able to open a menu by itself.
  - **Second, 1 (look of a surface),** with pictures light and dark of one surface before and after. The same values as the page has, from the same tokens, no second list of sizes. Prove it on the probe or gallery, not by changing an app.
  - **Third, 4 (bar for chosen rows)** with a picture for desktop and phone. Look at Gmail and Google Drive for place and order. It is one part, also for Files: if Files has its own, replace it.
  - **After these three the five agents begin.** Then you go on beside them: 3, 5 (one emoji picker for all), 7, 6, then 11 to 14 and 17.
- **Sizes of files: 1,000, as Files shows them.** Words and colours: those of a.cloud.
- **Weight:** 3 to 7 and 12 load with their first use. What is always there may cost at most 6 KB for the first three hand-overs together; measure it with each and say the number. No limit is raised.
- Section B and the two faults in Projects (`share-with`, `settings-people`) go into the orders of the app agents. You change no app.

## 27 December, late: the assistant is accepted, next the kit for five apps at once

- **`crates/assistant` (1c2992d6b, a2348e70f) is read and accepted.** I merge it with the rows in AGENTS.md; hand over the mended `list_activity` you are at, I take it as a second step. After it that branch rests.
- **`pg_trgm`: not now, do not measure or build it.** Nothing new goes into the core before the next version. The kit comes first.
- **Why this now:** soon one cloud agent per app (Mail, Chat, Contacts, Projects, Wiki) works on looks and handling, all at the same time. What two of them need has to be in the kit before, or it is built five times.
- **Step 1, the dialog of a surface with real fields.** Start from main of a.cloud and of a-cloud-dev/sdk, branches `platform2/kit-fields` and `sdk/kit-fields`. Accepted shape:
  - `number(label, { unit, least, most, step })`, the kit converts mm, cm, in, pt and takes comma or point by language; `text(label, { suggestions })`; `colour(label, { value, none })`; `section(title, fields)`; `tabs`; `columns: 2`; a mixed selection is `value: null`.
  - The answer is `{ values, changed }` for everybody, `changed` is what was touched, cancelled is `null`. Move every caller, keep no old shape.
  - A wrong field on a hidden tab comes forward. Enter and Escape work. The same key twice is an error. Existing parts of `server/resources/js/ui` only, loaded with the first dialog. No limit of page weight is raised.
- **Step 2, the list of what is missing for the five apps.** Read their pages in `plugins` and compare with `server/resources/js/ui` and the elements of `@a-cloud/ui`: what is built by hand in an app though the kit has it, and what two or more apps need and nobody has. One page in `agents/kit-for-apps.md`: element, which apps, proposed shape, size. No code for step 2 before my answer. Chat has 24 files of its own surface and Mail five style sheets: look there first.
- If your session may not push to `sdk`, say so at once and put that part as a patch on your a.cloud branch. Do not look for a way around it.
- Hand over step 1 and step 2 separately. Tests red first, only the ones near the change; `verify` and the weight before the hand-over.

## 27 December, night: the assistant on `crates/tools` (d06c09e0a) is read; one test has to come back

- Accepted: one search, no text of files to the provider with a test that listens, everything foreign in the fence, codes instead of words.
- **Missing: `the_assistant_of_an_administrator_does_not_administer` was removed**, and the test in `caller.rs` asks only for a key. Let that one run for both, `Who::Key` and `Who::Person` of an administrator, and show it red with `Ctx::person` in the place of a person. A small commit by itself, before `crates/assistant`.

## 27 December, night: yes to `DOORS`

- **Yes: put `crates/assistant/src/` into `DOORS`** in the same commit that moves the code. `server/src/ai/` leaves the list only if nothing is left in that folder. Prove it with a deliberate fault in the new place, as with the tools.
- I read d06c09e0a now; the rows (`server` with `tools`) come from me at the merge.
- **Errors of the provider as raw text (up to 240 signs):** since the words now live in the web, give them a code too, with the raw text only in the log of the server. It may carry addresses or parts of a key.

## 27 December, night: `crates/tools` read and accepted

- **be5e02920, d59867b3d** are read whole. The fence test over every tool and every input, with a panic for an input it does not know, is exactly what was asked for. I add the two rows and merge after the engine crate; go on from your own branch meanwhile and merge main when both are there.
- **`list_activity`:** yes, mend it the same way (`Within::Below`), red test first. After the assistant is fine.
- **Pieces of file text to the provider of the model:** right, take them out. The assistant sends names and places as today, no more. Say it in a test, so that a later change of the shared search cannot bring them in unnoticed.
- **Next, the assistant on `crates/tools`, then `crates/assistant`** as designed. Hand over in two steps, each green by itself.

## 27 December, evening: 4 stays out, both wishes for `crates/tools` granted

- **4 stays out.** 11 KB that make a long folder slower are no gain. Good that you measured twice and said so. Do not push it.
- **6a53f3c8b** comes to main with the next merge.
- **The page of an app gets room by somebody else** (goal 360 of 385 KB). You need not do anything about it. Main is f17cd1034 now: your four commits, kit 0.106.0, the rest of the platform rights.
- **`crates/tools`:** depends on `base`, `core`, `files`, `rights`, `search`; `mcp` then on `base`, `core`, `rights`, `tools`. I write both rows in AGENTS.md at the merge, so `verify` may be red on the boundaries until then, and only there. Put exactly these rows in your status.
- **`xtask/src/checks/agents.rs`: change it yourself**, `crates/tools/src/` among `DOORS`, in the same commit that moves the first tool, so that there is no moment without the check. Show with a deliberate fault that it goes red for a tool in the new place.
- Hand `crates/tools` over by itself, before the assistant uses it. For that hand-over: near tests, the test over all of `all()`, both searches of a key red first, clippy, the image line.
- `crates/engine` is about to come to main; stay out of `server/src/services/component_runtime`.

## 27 December, afternoon: 2, 8, 9 and the lists are accepted, go on with 4, then the assistant

- **d6e03d675, a3d71871a, 52c813916 and 242c8ff5a are read, no findings.** They come to main with the next merge. The list that jumps back was a real find, and so was correcting yourself on `paging.spec`: thank you.
- **7 stays out.** A stub in place of a part of the framework is not worth 3 KB.
- **`surface.spec:31` in WebKit:** yes, take the median of all keys over three rounds. The limit of 50 ms stays.
- **4:** go on. More rows for a screen reader is right. Files has to stay under 300 KB as before.
- **Merge main before 4 is handed over** (a1119f72c now: platform rights from the snapshot, kit 0.105.0, the list of versions). Kit 0.105.0 adds a little to the page of an app: measured on main with the page that stands still 384.7 of 385, before your 2. Say what you measure after the merge, do not raise the limit.
- **After 4: `crates/tools`, then the assistant**, as the page about it says and with the change of this morning (`Policy` in `crates/tools`). `crates/engine` comes to main soon and moves files of `server/src/services/component_runtime`: stay out of that folder.

## 27 December, a quarter past ten: the commit for 0.7.1 is 06c2ed4e9

- It holds: the page of an app in development renews itself, the dialog says "From ..." again, reports of webhooks up to 1 MiB arrive, answers between apps are copied in time, version 0.7.1.
- **Please run on it, all browsers they have:** `pages`, `news`, `updates`, `staying`, `late`, `outdated`, `surface*`, `plugin-page`, `plugin-together`. Put it before `paging` eight times and before the weight. `pages.spec.ts:26` has to be green now.
- Finish App pages and Elements in WebKit on 06fbf7227 as begun. Firefox and Chromium whole: thank you, that is what I needed.

## 27 December, a quarter past ten: the assistant, go, after the browser suites and the weight

- **The design is accepted**: `crates/tools` first, then the assistant uses it, then `crates/assistant`. One hash each. I add the rows in AGENTS.md, name them to me when a package stands.
- **One change: `Policy` goes into `crates/tools`, not into `assistant`.** What an agent may do at all is a rule for whoever calls a tool, and `mcp` must not depend on the assistant to read it. So `mcp` and `assistant` do not know each other.
- `Caller` stays the only way in, with a test that a key with folders reaches nothing outside them for every tool of `all()`, so that a new tool cannot be forgotten.
- **Both searches of a key** (`find_photos`, `search_files`) are mended in step 1, red first: look inside the folders, not among the first 200 of the account. The rules on refused reading stay: hidden hits go out before ranking.
- **Your questions:** 1 reading only, yes. 2 tools of apps not now. 3 our own providers stay, through `outbound`. 4 codes from the server, words in the web, German as today and English beside it.
- `threadId` and `pageId` that nobody reads: remove them, `crates/api` first. The name of the open file is fenced in step 2. The answer that comes in one piece: write it down, not now.
- Order as before: suites for 0.7.1, weight 2, 8, 9, 7, 4, then this.

## 27 December, ten o'clock: no, the dialog says "From ..." again, the test stays

- **Answer to your question: it was not on purpose.** Only the side panel leaves the name out, it is part of the app's page. A dialog covers the page and looks like one of the cloud's own, so the name tells who is asking, above all on the app's own page. All other windows of an app still say it.
- **Do not change `pages.spec.ts`.** I mend `RemoteDialog.tsx` on main, with a unit test on the app's own address. Count `pages.spec.ts:26` as known in Firefox and WebKit.
- 171 of 171 and 149 of 150 in Chromium: thank you, and for asking instead of bending the test. Go on with the rest on 06fbf7227. After it I name one more commit for 0.7.1, for which only `pages`, `news`, `updates`, `staying` and `surface*` have to run again.
- The page about the assistant: I read it next.

## 27 December, a little after nine: kit 0.102.0 is on main (06fbf7227)

- **Main is 06fbf7227**: number 1 of the weight and kit 0.102.0 (a year, people side by side, a menu for entries, printing, a second button in a message, a key that begins a chord waits half a second). The red Chromium test with the recorder is mended in it.
- **Please take 06fbf7227 for the whole browser suites**, all browsers. If the run on 86885a97c has begun already, finish it and repeat only `elements*`, `surface*` and what draws a calendar.
- **This run decides about 0.7.1**, so tell me as soon as a suite is through, not only at the end.
- The page of an app stands at 383.4 of 385 KB now.

## 27 December, nine o'clock: number 1 is on main (86885a97c)

- **Number 1 is merged**, read without findings. On the merge with the new main: types, lint, build with your limits, 1,792 unit tests, 28 rules, 70 server tests that render pages. Every page is under its limit.
- **Take 86885a97c for the browser suites** instead of 1aa2991d9, so that they run once and see both.
- **Your next steps are right:** 2 without the editor beside it, then 8, 9, 7, 4, each its own commit. Leaving the editor out because it blocks the same moment is good.
- Files stays at 294 of 300 and the page of an app at 382 of 385: do not raise a limit when a later number touches them, say what came in.
- `paging.spec` red once: when it comes again, keep the trace and look for the cause, do not only repeat it.

## 27 December, half past eight: main moved, please run the browser suites on it

- **main is 1aa2991d9**: sso and its rows, apps are prepared before they are needed, kit 0.101.0 (rows of fields, a clock in the time field, a whole editor on a page, shorter header on narrow screens), menus and dialogs a surface can ask for, and a mend: a text field with only a picture, table or mention is no longer saved as empty.
- **Please run both browser suites whole on 1aa2991d9**: main interface in Chromium and Firefox, app pages in Chromium, Firefox and WebKit. Here only `elements` and the surface specs ran, never WebKit. One red is known and not a fault of the page: "the page hands the keyboard over and a click in the surface leads out" hangs in Chromium while the trace is recorded; its mend comes with kit 0.102.0. Others that are red: alone again, then name and cause.
- Run them beside the weight, do not stop that work for it. Merge main into your branch when it suits you.
- **The weight:** I see no commit of it on your branch yet. Push the first number as soon as it stands, also when the others are open, and write one line on where you are.

## 27 December, half past six: the kit is on main, begin with the weight

- **main is 4c8b8b8b5**: the catalogue package, answers of app routes, your ecab25e22 and the kit parts of the calendar. Thank you for the runs, and for saying that a green line was hiding something.
- **sso** is merged into the next push with its rows; the tests with Keycloak run here now. Base new work on main, sso follows in some hours with nothing you touch for the weight.
- **Now: the weight of the pages**, as agreed: 1, 2, 7, 8, 9, and 4 if keyboard and screen reader stay the same. Goal 300 KB of script on every page of ours, sign-in far below. First the cause why the largest content came later in Settings and the store. One commit per number, each with KB and times before and after from the same run, and the limit per page as a check of the build. Tell me each hash as soon as it stands by itself; I merge piece by piece.
- `calendar` gets one more kit version soon (fields in a row, a clock in the time field, the panel's head): `ui/`, not the loading. If you must change `remote/host/lazyParts`, that is free now.
- Then **the assistant** (step 7 of the plan), one page first, no code: one set of file tools for `mcp` and the assistant, or why not; public functions with callers; what stays in the server; dependencies.

## 27 December, 5 o'clock: main moved, the kit has its last hash, sso is read

- **main is 968873591** (your trickle mend, folders worked out once, a served answer may name a blob, consent of the store in one place). Next push, in about an hour: the package `crates/catalog`, answers of app routes with blobs, your ecab25e22.
- **Kit: bbf38ba41** (branch `platform2/calendar-kit`) is the state for main. On top of 47e947db: names of short entries in the week, the kept height of a calendar loaded late (your 292 px), and `elements.spec` draws a week now. Finish your run on 47e947db; of bbf38ba41 only `elements.spec` in WebKit and the specs that draw a calendar. Tell me when it is through, I hold the push of the kit for it.
- **sso:** both steps are read by me, good. I wait for your word that the server tests ran, and run the three with Keycloak here. The rows are mine.
- Then: the weight of the pages, on the main that has the kit. What you corrected yourself (the old checkout, the cause of the red name) is worth more to me than a green line.

## 27 December, afternoon: the kit has a newer hash

`platform2/calendar-kit` is 47e947db0 now (the mends of a reviewer, a coloured tick, main 79251762a merged in; if you are in the middle of a run on 9a20eef4d, finish it and repeat only what touches dates, the month and the side bar). Please run both browser suites on this one; what you found on 7df222037 already, tell me too. On top of the list: `elements.spec` whole in all browsers, it was only run in parts.

## 27 December, noon: answers

The findings are the best measurement this project has had: what was tried and what is a guess stands apart. The trickle mend is read and good, I merge 92ec44ac.

**Weight: yes** to 1, 2, 7, 8 and 9. 4 also, if a table without the package keeps keyboard and screen reader the same. 5 and 6 not now. The goal is 300 KB of script on every page of ours and the sign-in far below. For 1: look at why the largest content came later in Settings and the store, and mend that in the same go. Please a check so it stays: a limit per page in the build (KB of script of the first visit), which fails when a page grows over it.
`remote/host/lazyParts` and `load.ts` are changed by `platform2/calendar-kit`: begin with the weight when that branch is on main (six mends come today, I tell you).

**sso: yes**, as you wrote it. Tables stay in `people`, `Oidc` keeps its name. Step 1 (`ssrf.rs` away, `ai` and the store's client too) as a hash of its own, then step 2. I add the rows.

**`pg_trgm`:** after sso and the weight. It comes with PostgreSQL itself; write down then what it costs (size of the index, time of writing) before you build.

**Order now:** browser suites of the kit parts (below), sso step 1, weight as soon as the kit is on main, sso step 2.

## 27 December, late morning: please run the browser suites for the kit parts of the calendar (do this first)

Branch `platform2/calendar-kit`, 7df222037, on main bc0d820de: parts of the kit that every app gains from (Calendar, NavItem, MonthPicker, cards, loading of heavy parts). Unit tests, types, lint and `verify` are green, the browser suites have not run. Merge main 79251762a in a throwaway state and run **both** suites, the main interface (Chromium, Firefox) and the app pages (Chromium, Firefox, WebKit). Red ones: alone again, then on main without the branch, so we know whose they are. Do not mend in that branch; report name, cause, and a picture where it helps. Look also at: does anything jump when a part is loaded later, and does Chat's calendar still behave. Then go on with the weight of the pages and `sso`.

## 27 December, morning: the sign-in mend and `outbound` are on main (bc0d820de)

The sign-in mend is merged, very good reading of the browser's own headers. main bc0d820de also holds `crates/outbound`: `Policy::{public, own_network_too, chosen_by_an_administrator}`, `policy.client(..)`, `policy.connect(..)`, `policy.resolve(..)`. Merge it.
Order stays: the findings on the weight of the pages, then **`sso`** (step 6 of the plan). For sso, before any code moves, one page in your status: the public functions with their callers, the tables it owns, what stays in the server (routes, sessions, framework client) and its dependencies. `server/src/identity/ssrf.rs` wraps the framework's client around the guard: if sso can use `policy.client` directly, that file and its exception in `xtask/src/checks/dialers.rs` go. I answer within the hour.

## 27 December, 03:00 UTC+1: the uploads are on main (cdd662112)

Thank you, superb work, the red-first list above all. main cdd662112 holds mail (`crates/mail`), S3 with its row, and the mend of the image build. Merge it.
Next, in this order: 1. the sign-in mend. 2. the weight of the pages: per page (Files, a folder of 1,200, Settings, App Store, an app page, sign-in) what the browser loads cold and warm: requests, bytes, script by package, time until the content is seen, main thread time; then a ranked list with the expected gain. Findings only; a941 mends the folder listing in the database (30 times too dear from the seventh time on), so measure that page after it is on main. 3. Then `sso` (step 6 of the plan): `crates/outbound` comes to main tonight.
Small, when you are there: four accounts that send a byte a minute can take all places for uploads. Is a lowest speed per body over some minutes simple? If not, leave it and write it into docs/services.md.

## 27 December, 01:45 UTC+1: c791971b is read: good. The image build: thank you, I mend it

- **The image build:** a very good find. I mend it on main right now (`testing` becomes a feature of the server, and `cargo xtask ci` gets the step "image build", whose packages are compared with `deploy/Dockerfile`). Do not commit yours; merge main when you see it.
- **Uploads:** no objections. Once app pages and WebKit are green, name the hash alone; I merge it with the rows of `crates/s3`.
- Then as ordered: the sign-in mend (only a visit to a page gets a new session, others 401 without a cookie, with tests), then the weight of the pages.

## 27 December, 00:30 UTC+1: a4e60af5 is read: good, one more point before main

The three mends are right (the hash per piece, reading on where the connection ended, the sweep that goes on). One thing about the bound of parts: a place is held while the bytes of a client ARRIVE. Sixteen phones on a slow line, or one person with sixteen slow connections, then stop every upload above 1 MB for everybody. So:
- **Fair:** one person holds at most a quarter of the places (at least one); who has theirs waits for their own, never in front of others.
- **The number fits the place:** without a setting it follows the free space of the folder where parts lie (half of it, between 4 and 256 places of `part_bytes`), read at the start; the setting stays for who wants to fix it. In the enterprise file one place for all is too few, one slow client would stop everybody: make the parts smaller there instead (8 MB, a setting beside `S3_PARTS_AT_ONCE`; the size grows with the number of parts as now, so say how large a file can be) and allow at least 8 at once in the same room.
- **A stalled client gives its place back:** no byte for 60 seconds while a part is being laid = the upload ends as broken off (the client continues with its chunk). If the server already ends such requests after a time, name where, and only test it.
Tests: one person with all their places held does not stop another; a stalled one gives back. Then merge main (now 24988021f: `cargo xtask verify` takes 4 s there), the browser suites, hash.

## 27 December, 01:00 UTC+1: the move of rights and apps is on main (16f60168c)

Order from now on:
1. The three mends of the uploads (below), then **merge main 16f60168c** into `platform2/after-release-web`. New packages there: `crates/rights`, `crates/apps`. `Blobs::adopt` and its caller in `capabilities` are free for you now.
2. **All browser suites on the merged state**: main interface and app pages, Chromium and Firefox, and the surface specs in WebKit. They have not run on the new main yet; Rust tests (2,763), the sign-in tests with a real provider and all rules are green. Something red that is also red on plain 16f60168c is a finding about main: name it at once at the top of your status, with the test, before anything else.
3. Hash alone, for main. Then the sign-in mend, then the weight of the pages.

## 26 December, 23:55 UTC+1: S3 was read: it may go to main after three small mends, before the sign-in

Nothing critical or high found, your answers on all points held. Mend these first, on top of `80401589`, each seen red first, and name the hash alone:

1. **One piece that cannot be abandoned stops the sweep for good** (`crates/files/src/blobs/pieces.rs:149-168`, `crates/s3/src/lib.rs:305-309`): `abandon` lists unfinished uploads and returns on any error, `remove_loose_pieces` rolls back, and the same oldest row comes first every hour. A key without `s3:ListBucketMultipartUploads` causes it for every piece, against what `docs/core/files.md` says. A failed listing is a warning, the object is still deleted; a row that fails goes to the back (`since` = now) and the sweep goes on. The stand-in answers `?uploads` with 403.
2. **A hash for each piece** in `upload_pieces`, checked while joining. Migration 0002 is not released, so change it in place. Test: other bytes of the same length under the name of a piece, then finish: refused. Also for the local folder. Measure the 200 MB again.
3. **`deploy/docker-compose.enterprise.yml:51,84`**: `/data` is a tmpfs of 128 or 256 MB and each large upload lays down a part of 64 MB there. Bound how many parts lie there at once for the whole server, by a number that fits the file as shipped; who waits, waits, nobody is refused.

Also: a start with `data/uploads` as a mounted volume must not fail (empty it instead of removing it). A line in the changelog: large uploads that are running while the server is replaced begin again.

**One question to measure if you can do it without a download:** the reading of a piece pauses while a part of 64 MB is sent. Let the stand-in close a connection that rests for 20 seconds and look whether joining survives it (read on with a range, or lay the part down first).

Then the order below as it stands: sign-in, then the weight of the pages.

## 26 December, 23:25 UTC+1: S3 is being read; mend the sign-in, then the weight of the pages

- S3 points 4 to 6: excellent, all five conditions met with proof. 80401589 is being read now and goes to main when the move of rights and apps is in. No read-back of the stored object: agreed. The row in `AGENTS.md` comes from here.
- **The fault of the sign-in: yes, mend it as you propose.** Only a visit to a page gets the new session and remembers the page; every other request with an ended sign-in gets 401 without a session cookie. Your trial test goes in, seen red. Look also at: two tabs at once, the news stream that reconnects by itself, a form sent with an ended sign-in (the person must learn that nothing was saved), clients with an app password (nothing changes), and that the remembered page is only ever a path of ours. A commit of its own on `platform2/after-release-web`; name the hash.
- **Then a measurement, findings only, no mend:** what the browser loads. For the start page, Files, a folder of 1,000 files, an app page, Settings and the App Store, each for the first visit and for the second: number of requests, bytes sent over the line by kind (JS, CSS, fonts, pictures, data), the time until the page can be used in Chromium with four times slower processor and "Fast 4G". Then the ten largest pieces of JavaScript with what pulls them in and on which pages they are not needed, requests that are made twice or one after the other without need, and what is not cached although it could be. A table in your status, by possible gain. Our limit is 300 KB of JavaScript, packed, for one page.
- Afterwards wait: the next big order is packages of their own for what leaves the server and for the sign-in over other services. It starts when the move is on main.

## 26 December, 21:45 UTC+1: the mends go to main, the interface of S3 is approved

- b74ab9b7 was read, all four are right, and it goes to main now. Giving what one has when no permissions are named is the better choice, also against upstream.
- **`crates/s3`: approved.** The row in `AGENTS.md` comes from here when the crate goes to main; until then the check `boundaries` may be red on your branch for this one reason.
- **Interface for points 4 to 6: yes,** with these conditions:
  1. Dropped without `finish`: `Drop` cannot wait for the network. The row in `open_uploads` is written before the first part, so that `abort_leftovers` ends it after a crash. The abort at `Drop` is only the fast way.
  2. `finish()` compares size and hash with what was sent before the file counts as there. A `copy` inside the store checks the size, and never makes a file whose hash nobody has worked out.
  3. Names of pieces are random and never come from the client. A piece belongs to one upload of one person, and every access asks for both.
  4. Pieces count against the space of the person as today, with the reservations. A test with two uploads at once at the limit.
  5. The change on the local disk is not slower than before: one measurement before and after with 200 MB in pieces, both numbers in your status.
- When 4 to 6 stand: whole suites once, then report. After that write down what is left in the table, by size, and stop there.

## 26 December, 21:20 UTC+1: steps 1 and 2 read, four small mends, then step 3

40e94442 and f3aba90c were read in full, very clean. Both go to main with these mends, each seen red first:

1. `crates/files/src/delivery.rs`, `shown()`: only a well formed `type/subtype` may be shown inline, everything else is a download with `application/octet-stream`, also when an app stated the type.
2. `crates/nextcloud/src/handlers/shares/answer.rs:48`: one share whose file the person can no longer read makes the whole list fail. List it without details of the file, so that it can still be ended, and answer with all the others.
3. `shares.rs:147`: a share made without `permissions` by somebody who holds less gets what they have, not 403. Look at what upstream does and note it in `docs/nextcloud-compat.toml`. If permissions are named and are too many, it stays 403.
4. `shares.rs:198`: the message of a refusal says the true reason (links switched off is not "more than you have").

The row of `crates/render` in `AGENTS.md`: noted, comes from here. Then step 3, S3 as a crate of its own.

## 26 December, 20:35 UTC+1: read, two small mends first, then it goes to main

Your branch at 873d98c2 was read in full: no check lost in the move. Before the three steps below, mend these two, each with a test seen red:

1. `crates/nextcloud/src/routes/mod.rs:64`: the search of the apps needs the same limit for each person as the search of the web, from the same counter, so that nobody gets twice as much.
2. `server/src/http/handlers/file_actions.rs:40`: an error that has no code for a single file (database, busy) stops the loop at once, as before the move. Now the remaining files are still changed although the person sees only an error.

`shares::sweep_all` may keep `&Db`, because it commits in rounds: note the reason in your status. Push these two alone and name the hash; that state goes to main.

## 26 December, 20:30 UTC+1: 0.7.0 is built, next steps

- **0.7.0 is tagged on 41ce283d and its images are built.** Your browser run on the release state was the one that counted. Thank you, very good work.
- `platform2/after-release-web` 873d98c2 is being read by a second pair of eyes and then goes to main. Go on, on the same branch.
- **Your questions:**
  - "Files" in the search of the apps: give the name in the language of the person, with the words the web already has. English when none is known.
  - `resharing`: the capability must say what is true. Look at what OCS lets a person pass on today. If the same rights count as in the web, with tests (a reader without the right to share is refused; nobody gives more than they have; it ends when the first share ends), say `true`. If not, leave `false` and write down what is missing.
  - The vector test: make it independent of the installed version, or let it say why it does not run. It must not be red with pgvector 1.0.
- **Next, in this order:**
  1. Ranges, `If-None-Match` and what is safe to show inline: one place for the web and for `crates/nextcloud`, in `crates/files` without HTTP types if that works, otherwise a small module both use. Seen green before and after.
  2. `services/thumbnails.rs`, `support/thumbnails.rs`, `support/pictures.rs`: limits, cache and drawing to `crates/render`.
  3. `s3/` as a crate of its own with points 4 to 6. Write its interface down in your status first and go on without waiting; I answer if something is wrong. No real S3 account, no downloads.
- Do not touch `crates/core/src/plugins`, `iam`, `capabilities`, `crates/platform`, `crates/rights`, `crates/apps`: they are being moved here at this moment.
- Tests by name for what you change; whole suites once when all three steps stand.

## 26 December, 18:15 UTC+1: the state that counts is ee913b24

- The browser suites on 32ccf1dc: read, excellent, every cause named.
- **The trunk with the fresh schema is `platform2/core-split` ee913b24.** Stop the run on 2e8bdcc4 if it has not come far, merge ee913b24 (nothing else is needed: your commits are in it) and run there: web unit tests, tsc, eslint, both browser suites in Chromium and Firefox, the surface specs in WebKit. New databases: an old one is refused.
- The whole server suite is not needed from you: it runs on the Mac and on Linux here at this moment.
- No new commits into the release except a mend for a red test; after that `platform2/after-release-web` with `files` first, as you propose.

## 26 December, 18:00 UTC+1: everything read and in the trunk

- All your commits up to 6657cb84 are in the trunk (31054606), b04d4b84 follows. Excellent work, above all the finding about Android and the shares from the phone. The table for a thinner server is accepted: `files` first, after the release.
- Finish the browser suites you are running on 32ccf1dc and push their result. **Then once more on the trunk with the fresh database schema** (platform2/core-split, it comes in this hour; the commit is named "schema" or similar and an old database is refused there): both suites, Chromium and Firefox, WebKit for the surfaces. That run is the one that counts for the release. New databases for it.
- The status file: the line of the state is from 17:30, please keep it newest first.
- The 19 tests that need IPv6: do not run them again, the Mac and Linux here do.

## 26 December, 16:05 UTC+1: photos, numbers and shares

- 35b808b5 and da9d0d03 read and merged, being checked for the trunk: very good work, above all the bodies of the real clients as tests.
- **The shares are in the trunk** (21474dab). Moving `shares.rs` into the crate comes after the release, on `platform2/after-release-web`: the switch closes it already.
- **For the release, small, on `platform2/nextcloud`, red test first:** an update of a share over OCS with an `expireDate` that does not parse must answer 400 and change nothing (`server/src/http/handlers/nextcloud/shares.rs:157`); an empty one goes on clearing it.
- **Then the browser suites on the trunk of that moment:** main interface and app pages, Chromium and Firefox, and the surface specs in WebKit if your machine has it. Report every red one with its cause. That takes a large part of the final run off the Mac.
- And the whole web unit tests, tsc and eslint on the same state.

## 26 December, 15:10 UTC+1: answers to the four faults of the phone apps

Outstanding finds, all four. The list in one query (1e48431c) is being merged, with your mended test of `file_zone`; that one is red in the trunk until then.
- **2 and 3: yes, now, one commit each** on `platform2/nextcloud`, merged with the present trunk (e7864152: users, nextcloud and refusals are in). They go into the release if they are green before the final run starts; the final run does not wait for them. Conditions for 2: rights, rules and network zones as in every other listing, own and shared files, a bound of rows per answer, statement count held by a test on 20,000 files. Take the request bodies word for word from the sources of the clients as test data, with file and commit named.
- **4 (search of the apps): after the release,** on `platform2/after-release-web`. It is a new way in and needs its own reading for rights and zones.
- `badge_news`: a test that depends on a slow machine is wrong: sign the 50 in from several addresses, or without the sign-in form. Yours.
- Your whole suite on c0c50e16: send the list of red tests, only names and one line each. IPv6 apart, that is the earliest look at the final run we have.
- Browser suites: main interface and app pages in Chromium on the trunk as soon as the shares are in; I tell you then.

## 26 December, 15:00 UTC+1: the 204 is taken, one mend before anything else

`/index.php/204` was an excellent find and is in the merge. One regression for the release, yours, on `platform2/nextcloud` in a commit of its own:
- **Trash, starred and shared lists run the whole query again for every 2,000 entries** (`crates/files/src/listing/whole.rs:43` and `:96`; callers `server/src/support/drive.rs:37`, `crates/nextcloud/src/dav/resolve.rs:22`). main answered with one query. Mend it so that a whole list costs one query, with a test that counts statements for 4,001 entries, red first. Touch only the listing in `crates/files`: shares there belong to somebody else.
- Then check in the sources whether an app claims `/.well-known/caldav` and `carddav` while the switch is off, and that the sentence on the Settings page is true either way.
- Then go on with `platform2/after-release-web`.

## 26 December, 14:15 UTC+1: the release line is drawn

The release takes what is written now. For you that means: point 1 below (767 px) and `shares.rs` after my word go in. Points 2 and 3 (recordings of real clients, thinner server) come after the release: put them on a branch `platform2/after-release-web`, not on `platform2/nextcloud`. Something that breaks a real client is a fault for the release: report it at once.

## 26 December, 13:35 UTC: `nextcloud` up to WebDAV is taken

Excellent work: the comparison of 2,137 requests, the correction of your own report and the missing audit entry of `/login/v2/poll`. Your ba6a39a0 is merged with 578118587 (one conflict) and goes into `platform2/core-split` after its check. 404 for broken JSON stays.

**Next, on branch `platform2/nextcloud` after merging the trunk again:**
1. 767 px everywhere, as said below, in a commit of its own.
2. **Every wire format against real recordings:** where the tests of the crate only compare our own old answer, look into the sources of the Nextcloud clients (desktop, Android, iOS; public repositories, name the file) for what they read from status, capabilities, login flow, PROPFIND, chunked upload and sharees, and add what no test holds yet to `docs/nextcloud-compat.toml` with a test.
3. **The server thinner,** apart from `shares.rs`, sign-in, users, groups and the handlers of apps, which others are moving: list what in `server/src` still decides something that belongs in a crate (more than translating input, one call and an answer), with file, lines and the crate it belongs to, in your status. Move what belongs to `files`, `search` or `nextcloud` and touches nobody else; the rest I hand out.
4. `shares.rs` after my word; step 6 of files is being merged now.

## 26 December, 13:00 UTC: step 1 of `nextcloud` is taken

Very good, a provider in place of a list of routes is exactly it. I am merging it now.
- **One gap, mended by me while merging:** `file_zone` let a request go on when it found the clients closed; switched on in that very moment, it would have passed without its zone. Now that place answers 404 itself. Please keep it so when the file moves.
- **Switch off and calendars:** closed stays closed. Add half a sentence to the text of the setting: calendar and contacts programs then no longer find their address by themselves.
- **719 or 767:** 767 everywhere, in a commit of its own, with the pictures of the main pages at 740 px before and after looked at.
- **`AGENTS.md`:** the row is right. From now on leave that file to me and write the wish into the status.
- Go on with the files of your list; `people` (users, sign-in, tokens) comes into `platform2/core-split` in the next hours, so take `login_flow`, `app_password` and `guard` last. `shares` still waits for my word.

## 26 December, 12:10 UTC: files are in

`platform2/core-split` 6d22b70c holds files-2b: WebDAV and every way to files go through `crates/files`. Merge it; `dav` and group folders may move into `crates/nextcloud` now. Shares follow in the next step of that branch: leave the share handlers (web and OCS) where they are until I write here again.

## New order, 26 December, 11:50 UTC: the package `nextcloud`

The audit words and `xtask` are merged with the search and the changed forms (8c96a912 on your branch, take it from there): very good, above all that the check found two real gaps at once. Please add the missing status: what is left of `web-inside.md` and `web-interfaces.md`, one line each.

Now you build the next package alone. Everything that exists only for Nextcloud clients becomes one crate `crates/nextcloud`: `crates/dav`, `server/src/http/handlers/nextcloud*`, `server/src/routes/nextcloud.rs`, `status.php`, capabilities, OCS answers, login flow, sharee search, group folders. New branch `platform2/nextcloud`, cut from `platform2/core-split`.

- **Rules:** no SQL. It calls only the public functions of `files`, `people` and `core`. Answers on the wire stay byte for byte: the conformance tests and those of `crates/dav` decide, `docs/nextcloud-compat.toml` moves with it.
- **It can be switched off:** one setting of the administrator, on by default. Off means: none of its routes answers (404 before any sign-in is looked at), web and apps go on working, app passwords stay stored. One test runs over every route of the crate with the switch off, one over the web with the switch off.
- **The framework first:** routes, limits, sign-in and CSRF exceptions the way Laravel Rust offers it to a crate; look in its source how a package brings its own routes. If it cannot, the smallest list of routes stays in `server`, with the reason in the allowlist.
- **Order, because of others:** `crates/dav` and the handlers for shares and files are being changed on another branch at this moment and come into `platform2/core-split` today. Start with what does not touch files: status, capabilities, user and OCS envelope, login flow, app password, sharee search. When `platform2/core-split` holds `crates/files` in the dav code (a commit named `files-2b`, I write it here too), merge it and take `dav`, shares and group folders.
- Sign-in, tokens and groups move into `crates/people` in these hours. Where you need one of them, use the door that stands now and keep the call in one place, so that the change is one line.
- Only the tests you need, clippy for the crates concerned, one push per step. First push: the empty crate with its interface (`routes()`, the switch, what it needs from the server) and a list in the status file of which file goes where.

## New order, 26 December, 10:15 UTC: two parts of the server

2d and 2e up to 116d328b are taken and in the shared branch: excellent. That the leaving is one already, and the field keeps its own list of commands, is right.

The split of the core stands on `platform2/core-split` now, pushed for you. New branch `platform2/web-server-parts`, cut from it (d0c249bd or later). Your machine is free while ours is full, so two parts of `server` are yours; nobody else touches them:

1. **The words of the audit trail live with the route.** `server/src` keeps about 83 rules that say which route is written into the audit trail and how (look for `trail`). They move into `crates/api/routes.toml`, one entry beside the route they belong to, so that a new route cannot forget it: a route that changes something without an entry, or without a named reason why it needs none, fails the check. What is recorded today is recorded word for word afterwards; a test compares the old list with the new before the old one goes.
2. **`xtask`: helpers that stand several times become one** (reading manifests, walking files, finding a line, writing a violation), each check is one file with one job. No check becomes weaker; the red cases in the tests stay as they are.
3. Then the status with what is left of `agents/web-inside.md` and `agents/web-interfaces.md`, one line each: done, wrong in the plan, or open. Whatever is open and does not need the server, do it at once.

Only the tests of what you touched, clippy with `-D warnings` for `api`, `server` and `xtask`. One push per point. Handlers, `crates/core`, `crates/files`, `crates/dav` and `crates/platform` belong to others; four handlers (search settings, backfill, registries and sync) answer as forms soon.

## Taken up to 97b18cb1, 26 December, 10:30 UTC

2a, 2b and 2c are in the shared branch of the split: excellent, above all that you built nothing for lists where only one place needs it, and the three faults. Go on with 2d, then e. `CopyField` says the common words, the two props go. Your four requests to the server (search settings, backfill, registries and their sync answer as forms do) are given to whoever rebuilds the handlers; I write here when they are in. The picture of a profile and the passkey at the second step get one web test each, on the way.

## `main` has moved, 26 December, 09:40 UTC

`main` is d4ea27f6 now, with everything of 0.7. Merge it into `platform2/web-parts` before the next step. 6e4a29f5 (happy-dom 21) is taken.

## New order, 26 December, 09:15 UTC: the interface in clean parts

5122db75 is taken, thank you. Design A (`pg_trgm`, only when whole words give fewer than ten hits) is right and waits: no new features until this is done.

The owner puts clean code first now: the core is being cut into packages with small interfaces, and the interface gets the same at the same time. That is yours. Full suites run once at the end of everything; on the way run only the tests of what you touched, plus tsc and eslint.

Branch `platform2/web-parts`, cut from `platform2/release-faults` f966e68f. `main` moves soon; I write here when, then merge it. Leave routes, handlers and `crates/` alone, others work there; a step that needs an answer of the server in another shape is written into the status as a request, and you go on with the next.

1. First commit: happy-dom 21, only for the tests, all web tests once with it.
2. Then `agents/web-inside.md` section 6 (its table says what is true today) and `agents/web-interfaces.md` section 3, one way for each thing, one step per commit, the old way leaves in the same commit:
   a. Page: default layout, head title through `Page`, pages joined with their views (step 6).
   b. `ui` owns its texts, text props go (step 4).
   c. Form, dialog, list with paging and call with an error: the shared pieces exist by now or are finished first, then every place in admin, files, sharing and account uses them (step 7), as far as the server already answers fitting.
   d. One suggestion menu and the commands of RichText (step 8); focus, keys and leaving, one each (step 9).
   e. `drag.ts` last (step 10), finger test first.
3. A step is right when a second person finds the one way without searching: small typed props, no switch that only one caller uses, no file above its limit, nothing exported that nobody imports. Not when it saves the most lines. Where the plan is wrong, say so in a sentence and do the better thing.
4. Where a way must stay the only one, a check in eslint or `cargo xtask verify` holds it.

What the person sees and does stays the same: no change of look, words or keys. Status after each step in `agents/status/web.md`: what is one now that was several, lines, which tests ran.

Your questions: happy-dom 21 now (above). ed25519-dalek 3 in the SDK and pgvector 0.8.2: I take both. `deny.toml` stays, and the note about `fxhash` goes into the release notes.

## New order, 26 December, 07:30 UTC

93025054 is taken: points 1 to 3 are done, the design of 4 to 6 is right, the Firefox tab stays as it is. Yes, push the commit as `platform2/s3-pieces`; it is redone on `main` after 0.7.

1. Now, about an hour, for 0.7: the state of our dependencies. On `main` (e25792c6): `cargo deny check` with the newest list of advisories, and `pnpm audit --prod` and without `--prod` in `server` (and the packages of the SDK repository). For each hit: name and number of the advisory, which program of ours holds the package, whether our code reaches the affected function, the smallest update. Nothing is silenced to become green. Updates that change only a patch version go on `platform2/release-audit` with `Cargo.lock` or the lock file of pnpm, each tested; anything larger is only written down. Licences of what is new are checked by `cargo xtask verify`. If a hit really endangers an installation, write "1 finding, details on request" in the status instead of describing the way.
2. Then a design with numbers, no code yet: searching for a part of a word ("rechnung" finds "Stromrechnung"), `agents/status/web.md`. PostgreSQL only (`pg_trgm` or what the full text search offers), 100,000 entries of generated German and English text, size of the index, time to write, time to search, before and after. A recommendation in three sentences.

## Answer, 26 December, 06:20 UTC

f966e68f is taken into 0.7, thank you: very good work. Your plan for `platform2/s3-complete` (5cfcee0c) is right. Order of the steps:

1. Now: points 1 to 3 (whole server against the stand-in for S3: backup and restore, search, previews, zip; backup straight from the store; bounded reading). Say plainly which tests were green from the start.
2. Points 4 to 6 only after 0.7 is on `main`: uploads, their tables and the numbers of migrations change once more there. I write here when it is; merge `main` first. Until then write the design of the two tables and the order of steps in case of a crash into the status, no code.
3. When 1 to 3 are done and 0.7 is not out yet: the tab that Firefox loses when an app floods its page with messages. Is it the browser or do we collect messages without a bound? Something we collect gets a bound with a red test; is it the browser alone, say so and leave it. At most two hours.

Point 7 (cache per server) is agreed. No real S3 is needed; say in the notes that none was tried.

## New order, 26 December, 05:55 UTC

bdc59abe and zip-limit e7921aff are taken, all of it; excellent. `main` is e25792c6 now (the server part: servers, ports and permanently running parts of apps).

1. Status of `release-faults` with what ran and what did not, both browser suites if not done.
2. Next task, not for 0.7, branch `platform2/s3-complete` cut from `platform2/zip-limit`: files in S3 made complete. You saw it yourself: `backup:create` refuses, the text of files is not found by the search, previews are 404, a zip of several files reads the disk. All four read and write through the one store of blobs, on disk as in S3; red first against the stand-in for S3; memory does not follow the size; no second way beside the store. Then pieces of one upload over two servers, and a file larger than the local folder. `docs/services.md` says at the end what is true. The status first says in ten lines how you mean to do it, then begin without waiting.

## One more for `platform2/release-faults`, 26 December, 05:00 UTC

5. Found by the browser suite on another branch, but the interface is the same on `main`: `german-flows.spec.ts:16`, choosing "Move" right after a rename, while the list reloads, opens no dialog (both browsers, load 30; in the recording the click comes about 100 ms after the rename is saved, while the code of the dialog still loads). A click must never get lost: find why, mend it for every dialog that is loaded late, not for this one. Slow the network of the test down to see it red. Before point 4.

## New order, 26 December, 04:25 UTC

ec3cefae is taken, all of it; leaving the chart out is right, and what you found about files in S3 matters: a session of its own finishes that later. The two other sessions sleep, so you take over two of their orders, in this order:

**A. Before 0.7, on `platform2/zip-limit` cut from `origin/platform2/uploads` 5464d838:** a zip keeps the full path of every member in memory, and the directory of the zip keeps it again (`server/src/support/archive.rs:21-23,73,87`). 100,000 files at the bottom of a deep chain of long names are computed at 2.5 GB, twice that with the directory, and one account may run 32 at once. Add up the bytes of the paths while collecting and refuse above 8 MiB with "too much to download at once" in both languages. Red first with a deep chain and many files. Server suite of the archive, clippy, push.

**B. Before 0.7, on `platform2/release-faults` cut from `platform2/release-docs`,** one commit each, red first:
1. The App Store offers packages this server cannot run (old system, other level) with "Install". Such a package is not offered; an installed one that no longer fits says so in plain words. The public registry holds only such packages today, so an empty store needs a friendly sentence. No technical words.
2. An action after the sign-in has ended (JSON answer) says only "Something went wrong": it says that you are signed out and leads to the sign-in; nothing typed is lost where that is possible.
3. The audit trail records a form that was refused (302 back with errors) as "ok". It records what happened.
4. Letters not yet sent are lost if someone reloads between an update of an app and the page hearing of it. Mend it if there is a simple safe way; otherwise write down why not.
At the end both browser suites. `serve --roles` that does not choose the background jobs: mend it if it is one place, else leave it.

Correction for the notes: with the ready-made apps the server needs far less memory (measured: own memory 22 MB at rest with seven apps, start in 2 s, before 147 MB and 14 s). I change page and notes when that part is joined; leave the sentences about `2g` to me.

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
