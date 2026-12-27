# What the kit lacks before five apps are worked on at once

Read: `plugins` at 495c87e4 (pages and surfaces of Mail, Chat, Contacts, Projects, Wiki), against `ui/` of a.cloud and `@a-cloud/ui` 0.107. Nothing is built. Mail 6,500 lines, Chat 8,200, Contacts 4,200, Projects 14,000, Wiki 6,000.
Size: **S** under 100 lines, **M** 100 to 300, **L** more, all with tests, estimated. "Host has it" means that a.cloud draws it for itself already and only the way to the apps is missing.

## A. Needed by two or more, nobody has it (in the order I would build it)

| # | Element | Which apps, how today | Proposed shape | Size |
| --- | --- | --- | --- | --- |
| 1 | **Look of a surface** | Mail (5 style sheets, 201 lines), Chat (3, 452 lines), Projects, Contacts. Each brings its own base, focus ring, buttons, chips, check box and scroll bar; Mail and Chat each draw their own icons (94 lines). Heights of 24, 26 and 30 px and weights of 650 come from there | `import '@a-cloud/ui/surface.css'`: base and classes for button, icon button, chip, check box, row, field, on the tokens of a.cloud. `icon('star')` gives the same icon as on a page | L |
| 2 | **Dialog that asks** | All five: three `Confirm`, `useSure`, `Buttons`, about 50 times Cancel written by hand, once as text and once with an edge; Wiki asks inside the page, not in a dialog | `<Dialog confirm={{ label, danger, disabled }} onConfirm>`: a.cloud draws both buttons and says Cancel itself. Host has it | S |
| 3 | **Access** | Contacts (book), Wiki (restrict), Projects (`share-with`, members): people, a role each, remove | `<Access roles entries found onSearch onAdd onRole onRemove>`. Host has it as `AccessDialog` | M |
| 4 | **Bar for chosen rows** | Mail, Contacts, Projects, Wiki, Chat: count, all, none, actions; at a different place and in a different order in each | `<SelectionBar count total onAll onClear>` with the actions as children, over the list, folding into a menu on a phone | M |
| 5 | **Reactions and emoji** | Chat (own picker, 51 lines), Wiki (six in a menu), Projects (six others in a menu) | `<Reactions given onReact>` on pages, and `surface.emoji({ at })` for Chat, both with one picker | M |
| 6 | **Comments** | Wiki (`Comments`, `Write`: 192 lines), Projects (250 lines; answers are pushed in with an em space) | `<Comment author at edited actions>` with the text as child and answers as nested `Comment` | M |
| 7 | **Attached files** | Mail (tiles, 90 lines of surface), Chat, Wiki, Projects: picture or kind, name, size, remove, look at it large | `<Attachments files onOpen onRemove>`, tiles or rows; a picture opens large. Host has `Tile`, `FileTypeIcon`, `Lightbox` | M |
| 8 | **Answers and errors** (`useAct`) | All five have their own (38 to 107 lines): busy, message, words for a refusal. Only Contacts and Projects tell "offline" from "refused" | `useAct()` in the SDK: `run`, `ask`, `busy`, `message`; words of a.cloud for offline, no right, gone, fault | M |
| 9 | **Words with numbers and times** | `fill`, `count`, `when`, `size` copied in Mail, Contacts, Wiki, again in Chat and Projects. **The same file has two sizes:** Mail and Wiki count with 1,000 as a.cloud does, Chat and Projects with 1,024 | `useFormat()`: `fill`, `count`, `many`, `when`, `size`. `DateText` stays the way where a date stands alone | S |
| 10 | **Search while typing** | All five, ten times: a wait of 0, 150 or 200 ms and "only the newest answer counts". Two in Projects (`share-with`, `settings-people`) lack the second: a late answer can replace a newer one (from the code, not tried) | `useFound(ask)` gives `{ found, onSearch }` for `PeopleField`, `RichText`, `Access` | S |
| 11 | **Labels with a new one** | Mail, Contacts, Projects: four ways to choose labels and make one on the way; Wiki has a text field with commas | `<MultiSelectField onCreate>` | S |
| 12 | **When?** | Mail (snooze, send later), Chat (remind, own field for the time), Projects (day and time) | `<MomentPicker choices onChoose>`: named moments, then day and time | S |
| 13 | **Height of a surface** | Mail three times, Projects once: measured in the frame, sent to the page, set there | `<Surface height="content" most={4000}>` | S |
| 14 | **Pages of a list** | Contacts and Projects build a pager; `Table` has `page` | `page` and `onPage` on `List` too | S |
| 15 | **Menu of a surface, two gaps** | Chat needs the key beside an entry. A menu after a long press is refused: only a click or a key counts (from the code, not tried on a phone) | `keys` on an entry; `surface.onHold(element, fn)`, after which a menu may open | S |
| 16 | **Keys that live in a surface** | Mail and Chat keep a window of keys by hand (100 lines), because `?` of a.cloud only knows the keys of the page | `<Hotkey keys label>` without `onPress`: only told in the window of `?` | S |
| 17 | **Too long a text** | Contacts and Projects cut every text themselves (`short`, `fitting.tsx`), because one text over the limit makes a.cloud refuse the whole page | the SDK cuts what is only shown (titles, marks) to the limit, never the value of a field | S |

## B. The kit has it, an app builds it by hand (work for the agent of the app)

| App | What | Use instead |
| --- | --- | --- |
| Mail | `surface/list/menu.ts` (96 lines); `color-scheme` in five style sheets, which the frame sets anyway; `KeysDialog` | `surface.menu`; delete; the window of `?` with 16 |
| Mail, Contacts | a line with "Undo" in the page | `Toast` with `action` (8 seconds; Mail sometimes needs longer, so `Toast` gets `seconds`, S) |
| Chat | `Popup` with `Choices`, 7 menus; the list of files drawn as a table in the surface (144 lines) | `surface.menu` with 15; `Table` on a page, with sorting and paging |
| Chat | `Shortcuts` (75 lines) | the window of `?` with 16 |
| Wiki | `PeoplePicker`: a search field with a list below | `PeopleField`, as Chat and Contacts do |
| Projects | search for people in `share-with` | `PeopleField`, later 3 |

## C. Looked at and left with the app

The writing field of Chat (`RichField`, `editor`, `drawing`, `written`, `markup`: 475 lines) has one user; the pages have `RichText`. The same holds for the rail of Chat, swiping in Mail, the tree of Wiki and the fields of Projects. Drafts and "not saved" are three different things in Contacts, Wiki and Projects, and `Page unsaved` covers what they share.

## What to decide

1. **Which of A comes before the five agents start.** I would take 1, 2, 4, 8, 9, 15 and 16: they touch every page or the look, and done later they mean five changes. 3, 5, 6, 7 are needed by three or four and could follow while the apps are worked on. The rest is small and goes in between.
2. **Weight.** `plugins/View` stands at 384.0 of 385 KB. 3 to 7 and 12 would each load as a file of its own with first use. 2, 11, 13 and 14 change what is always there, so something else has to leave that page first; I would measure that before the first of them.

If nobody answers I begin nothing of this. Where an answer leaves a choice open I take 1,000 for sizes, as Files shows them, and the words and colours a.cloud has.
