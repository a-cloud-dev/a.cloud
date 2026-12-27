# One interface for every app

Apps are built from finished components in `server/resources/js/ui`. An app decides what is shown, never how a box, row, title or button looks. ESLint enforces it (`server/eslint.config.js`): no raw primitives (`@/ui/shadcn/*`), no own boxes (`rounded-* border`), no own `<h1>` or `<table>`, no arbitrary Tailwind values. When something is missing, add it to `ui` so that every app gets it.

## The frame, the same in every app

| Place | What | How an app fills it |
| --- | --- | --- |
| Top bar, middle | Search of the current app; without one, search everywhere | `<AppSearch … />` from `@/ui/AppSearch`, never a search field of its own elsewhere |
| Top of the sidebar | One create button with the main action of the app; the arrow holds everything else | `useAppPrimary({ label, icon, run })`; more entries with `useContributeNewEntries` |
| Top bar, gear | Settings of the current app | `useAppSettings(open)` |
| First line of the content | The title as a heading, without a surface or a line; it scrolls away and then stands in the top bar | `Page`, or `PageHead` where the page draws its own scroll area. Never a second bar |
| Top bar, right | What is done with the page: one main button, the rest as icons or under More | `useAppPage`; for an app the buttons in its `AppHeader` |
| Sidebar | Places in the app | `SideList`, `NavItem`, `NavSection` |

There is exactly one filled button per view: the create button, or the confirming button of a form or dialog. Other actions are `outlined`, `text` or icons.

## Content

| Need | Component |
| --- | --- |
| Rows | `List` and `Item` (`plain` inside a card). Title, description, meta, `actions` on hover, `trailing` always visible |
| A table with columns | `Card flush` with `@/ui/Table`, and `footer` for paging |
| Titled group | `Section` (`framed`, `collapsible`) |
| Settings block | `Card` |
| Clickable preview or card | `Tile` in `TileGrid` |
| Nothing there yet | `Empty`, with the action that changes it |
| Views of one place | `Tabs` for state, `TabLinks` for pages with an address |
| A new or changed name | `NameField`, in the row it belongs to |
| "Are you sure?" | `InlineConfirm` under the row or button, `ConfirmRow` in a table |
| Side panel, popover, menu, dialog | `Drawer`, `Popover`, `Menu`, `Dialog`. A `Popover` that shows one thing to read takes `focus="panel"`: the card itself has the focus, not its first button |
| A heavy part loaded when it is first needed | `lazyView`. It is drawn the moment it has arrived; React's own `lazy` with `Suspense` holds it back for up to 300 ms |
| Entries on paper | `PaperSchedule`: the same entries as a table, a list or a year without anything to press |
| Entries in time: day, week, month, year, list | `ScheduleGrid`. A year shows `counts` for its days instead of entries. `sideBySide` gives each of the `lanes` a column of the day, with the entries that name it. Takes plain entries and answers with keys and spans. Entries at the same time stand side by side and take the free room to their right, a later one may lie over an earlier one below its title. What has no readable room is counted and listed behind the number. A firm entry is filled, one that is over is pale, one not answered is only outlined, a tentative one is hatched; `also` marks further calendars holding the same entry, `check` puts a tick before the title, which the space bar sets too, also in a list. The wheel over a month turns it once for each movement, and only when nothing there can scroll that way; with ctrl or cmd it makes the hours taller where the page takes `onHourHeight` |
| A day out of a month | `MonthPicker`. A small month: in the side bar, and the one in `DateField`. Turning its page and walking with the keys choose nothing: a click, Enter or Space does. Days before `min` cannot be chosen |
| A tick, a colour and a menu in the side bar | `SideList` with `check`, or `TickItem` alone; with `signal` the box itself has the colour. In the narrow side bar the box stays and the name is a tooltip |
| Something in the side bar that does not work | `ProblemSign`: a warning sign with the reason and one action |
| Things inside things that people sort: pages, folders, chapters | `SortableTree`. Arrow keys walk, Shift and arrow keys move, dragging does the same; only the answer of `onMove` changes the order |
| Who has access: people, groups, roles, link | `AccessDialog`. Search and changes go out as callbacks, `density="compact"` for small lists |
| Formatted text with lists, tables and images | `RichText`, see below |
| A formatted text inside a form | `RichInput`: label above, a small toolbar, tells what is written while it is typed |
| Fields beside each other | `Row`. They share the width, a date takes a little more, and a button beside a field stands on its line |
| An action that must not stand out in a form | `Button variant="quiet"`: normal weight, muted; with `aria-expanded` when it shows and hides something |
| Choosing one value | `SelectField` in forms, `Select` in toolbars, `SegmentedControl` for two to five visible choices |

## As few popups as possible

A window over the page hides what the question is about. Take the first line that fits:

1. **Do it and offer undo.** Moving to the trash, renaming, archiving: `notify` with an action.
2. **Edit in place.** One name, one address, one label: `NameField` where the result appears. Enter saves, Escape cancels, an error stays at the field.
3. **Ask in place.** What cannot be undone: `InlineConfirm` where the thing is. The focus starts on Cancel.
4. **Choose from a menu.** A few known targets: a submenu instead of a window with a list.
5. **Open a side panel.** Longer forms: `Drawer` or `ResizablePane`, so that the page stays visible.
6. **Open a dialog** only for a task of its own with several steps or fields (sharing, moving to a folder), or for a security check.

`window.prompt`, `window.confirm` and a dialog on top of a dialog are never used.

## A neutral kit

`ui` is the kit of the platform, not a place for one app:

- A component is named after what it does, not after the app that needed it first.
- It holds no app name, no text and no data of an app. Its own words it reads from `@/i18n`; only what the place decides, such as a label or a title, comes in as a prop.
- What only one app can ever use belongs in that app and is put together from the kit.

## Rich text

`RichText` from `@/ui/RichText` takes plain data and callbacks only, so a page without DOM access can drive it.

| Prop | Meaning |
| --- | --- |
| `value`, `onChange` | The document as JSON, `null` when empty. A value that comes back late never overwrites newer typing; any other new value replaces the text without an undo step |
| `readOnly` | Shows the text without tools |
| `mentions`, `onSearchMentions` | People `{ id, name }` to offer after `@`; with the callback the app searches, without it the list is filtered |
| `images`, `onUpload` | `{ src, url }` says where the picture with the reference `src` is loaded from: a path of this server, a `blob:` address or an embedded picture. `onUpload(file)` stores a PNG, JPEG, GIF or WebP file of up to 10 MB and answers with `{ src }` |

The schema is `document/schema.ts`, the limits are in `document/limits.ts`: 20,000 nodes, 32 levels, 1,000,000 characters. A document outside them is not shown but named, and an edit beyond them is refused.

## Between the apps

`@/features/connect/light` knows what a person, file or topic can lead to. Every app offers the same entries with the same words and icons, so people learn them once:

- `startIn(app, intent)` opens the other app with the form already filled in. The app receives it with `useIntent(app, receive)`.

The target opens ready to confirm: nothing has to be typed again, and nothing is sent before the user confirms.

## Components for plugins

`ScheduleGrid`, `AccessDialog` and `SortableTree` take plain data and callbacks: no class, no style, no ref, no HTML and no function that returns text. A page without access to the DOM can therefore describe them. Their own words they read themselves.

`resources/dev/components.html` shows all three with data of its own. `pnpm build:gallery` builds it, `pnpm exec vite preview -c vite.gallery.config.ts` serves it at `/components.html` (`?theme=dark`, `?lang=de`), and `resources/e2e/components.spec.ts` drives it.
