# Interface

The web interface is built on shadcn/ui (Radix primitives, Tailwind 4, lucide-react). Its style is neutral surfaces, thin dividers, colour only as a signal, dense controls.

Features and pages of apps are put together from the components in `server/resources/js/ui`. A feature decides what is shown, never how a box, row, title or button looks. ESLint enforces it (`server/eslint.config.js`): no raw primitives (`@/ui/shadcn/*`), no own boxes (`rounded-*` with `border`), no own `<h1>` or `<table>`, no arbitrary Tailwind values. When something is missing, add it to `ui`, so that every page gets it.

`ui` is the kit of the platform, not a place for one feature. A component is named after what it does. It holds no app name, text or data. Its own words it reads with `useT()` from `@/i18n`; only what the place decides, such as a title or a label, comes in as a prop.

## Tokens

They live in `server/resources/css/tokens.css`, with light and dark mode via `.dark` or `[data-theme=dark]`. Features use the Tailwind classes generated from them and never raw values: `h-[13px]`, `bg-[#…]` and `w-(--x)` are rejected by ESLint.

| Token | Value |
| --- | --- |
| Surfaces | background `#fff`, sidebar `#fbfbfa`, muted `#f4f4f2`, hover `#efefed` |
| Lines | border `#e9e9e7`, input `#dcdcd8` |
| Text | foreground `#1f2023`, muted `#484a50`, subtle `#686a71` |
| Accent | primary `#5e6ad2`, only for the primary action, focus and selection |
| Signals | ten `signal-*` colours for status, type, priority, labels (8), avatars and app icons |
| Radius | 4 (chips), 6 (controls, cards), 8 (dialogs, menus) |
| Type | 12, 13, 14 (base), 16, 18, 20, 28 |
| Sizes | control 32, dense 28, row 36, toolbar 44, sidebar 224, panel 480 |

## Styling

Styling is Tailwind on the tokens only. `server/resources/css/global.css` is a small scoped reset in the `base` layer (box-sizing, body font and colour, focus ring, selection, `sr-only`, reduced motion). Tailwind preflight stays off, because it would restyle headings, lists and buttons everywhere at once. The layer order is `theme, base, components, utilities`. ESLint rejects any import of `@mui` or `@emotion`. The folder `ui/theme` holds sizes in pixels for the few places that need numbers (`tokens.ts`) and the signal colours (`signal.ts`).

## Layers

- `ui/shadcn/` holds the primitives. Only `ui/` may import `radix-ui`, `cmdk`, `sonner` and `cva`.
- `ui/` holds the components features use. Their main props are listed below. A missing component is added here, once, not built inside a feature.
- Features compose `ui/` components and Tailwind layout classes (flex, grid, gap, padding from the scale). They carry no visual style of their own.
- A button shows one icon: in front, or a chevron behind when it opens something, never both. The types do not allow two.
- A button takes no `className` in a feature. Its look comes from props, its place from the parent. Icons are passed as `icon={PlusIcon}`, so the button draws every one in the same size and stroke. ESLint enforces both, and bans `[&_svg]:…` selectors that restyle another component.

## Hooks, effects and state

- `features`, `pages`, `layouts` and `apps` hold no effects and do not touch the browser. In `ui/` and `remote/host/` an effect stands beside its component. A hook that only renames `useEffect` is not written.
- A hook of our own needs two using files, or a state machine worth its own test. `ui/hooks/` holds only hooks that are shared; every other hook stands beside its user. No two exported hooks share a name.
- A plain function that touches the browser is not a hook and lives in `ui/dom/`.
- One subject, its store and the hooks that read it stand in one file of `ui/`: `appBar.ts`, `hotkeys.ts`, `theme.ts`, `slot.ts`, `newEntries.ts`, `recentItems.ts`, `arrivals.ts`.
- A feature that listens uses `useWhileMounted(start, heard)`. `heard` is always the one of the newest draw; what `start` reads itself stays as it was at the first.
- State that distant parts share lives in a `createStore` of `store.ts`, never in a listener set by hand. State of one component is `useState`, as many as it needs, never a copy of its props.
- A part of `ui/` reads its own texts with `useT()` from `@/i18n`; what a page passes in is only the page's own words, such as a title or a label. `ui/` knows neither `features` nor `http`.

`cargo xtask verify` checks the hooks and stores (`web-hooks`), ESLint the rest. What was there before stands in `docs/web-hooks.toml`; that list only gets shorter.

## The frame of a page

| Place | What | How it is filled |
| --- | --- | --- |
| Top bar, middle | Search of the current page, else search everywhere | `BarField` |
| Top of the sidebar | One create button with the main action; the arrow holds everything else | `useAppPrimary({ label, icon, run })`; more entries with `useContributeNewEntries` |
| Top bar, gear | Settings of the current page | `useAppSettings(open)` |
| First line of the content | The title as a heading, without a surface or a line; it scrolls away and then stands in the top bar | `Page`, or `PageHead` where the page draws its own scroll area. Never a second bar |
| Top bar, right | What is done with the page: one main button, the rest as icons or under More | `useAppPage`; for an app the buttons in its `AppHeader` |
| Sidebar | Places | `SideList`, `NavItem`, `NavSection` |

There is exactly one filled button per view: the create button, or the confirming button of a form or dialog. Other actions are `outlined`, `text` or icons.

## One component per job

| Job | Component |
| --- | --- |
| Rows | `List` and `Item` (`plain` inside a card). Title, description, meta, `actions` on hover, `trailing` always visible |
| A table with columns | `Card flush` with `@/ui/Table`, and `footer` for paging |
| Clickable preview or card | `Tile` in `TileGrid` |
| Side panel, popover, menu, dialog | `Drawer`, `Popover`, `Menu`, `Dialog`. A `Popover` that shows one thing to read takes `focus="panel"`: the card itself has the focus, not its first button |
| Fields beside each other | `Row`. They share the width, a date takes a little more, and a button beside a field stands on its line |
| An action that must not stand out in a form | `Button variant="quiet"`: normal weight, muted; with `aria-expanded` when it shows and hides something |
| Choosing one value | `SelectField` in forms, `Select` in toolbars, `SegmentedControl` for two to five visible choices |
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
| Empty state, empty note, full-height blank | `Empty` (`layout` is `page`, `fill` or `note`; the icon is optional; text is `body` or `children`) |
| Loading placeholders | `Skeleton` (one bar, or `rows` for a busy status block) |
| Notices and undo toasts | `notify` and `notifyError` from `ui/dom/snackbar`, shown by sonner |
| One of several options as radios | `RadioList` (`label` may be a node; options take `hint` and `disabled`) |
| One of several options as a segmented control | `SegmentedControl` (`items`, `block`, `iconOnly`, optional `shortcut` tooltips) |
| Choose several from a list | `MultiSelectField` |
| Type to filter one option | `Combobox` |
| Keyboard navigation of rows | `useListKeys(searchSelector?, rows?)` |
| Keys in a `List` | Built in: the rows are one stop of Tab, the arrows, Home and End lead through them, Enter opens. What stands inside a row keeps its own stop and its own keys |
| A colour before a menu entry | `icon` with a `Dot`; an app gives `signal`, and `signalLabel` where the entry does not say the name of the colour |
| Who gets the focus when a side panel opens | `SidePane` with `takesFocus`, for the panels of all apps: the panel, when a person opened it by a press or by Enter, unless a field in it wants the focus. Never a panel that opens by itself, with the page, while somebody types or goes through rows by arrows. A panel that shows what is selected, as the details in Files, has no `takesFocus`. Closing gives the focus back to what opened it |
| Anything that floats at an element, a rectangle or a point | `Popover`; `FloatingToolbar`, `TriggerMenu` and the pickers are built on it |
| A row in a list of choices | `Option`, in `Combobox`, `MultiSelectField`, `TriggerMenu` and `InputSuggestions` |
| A colour button with its palette | `ColorButton` |
| Tabs | `Tabs`, or `TabLinks` for pages with an address |
| The mark of an app | `AppMark`. A plugin brings its own picture, `apps/icons.tsx` holds only those of the core |
| An entry of a side list that acts instead of leading somewhere | `NavAction` |
| A level or a share | `ProgressBar tone="meter"` |
| Asking before something final | `InlineConfirm`; `ConfirmDialog` only when the question concerns the whole page |
| Naming or renaming | `NameField` |
| Asking for fields and saving them in a dialog | `FormDialog` |
| Settings that are changed and saved in place | `useSettingsForm` from `ui/hooks/useSettingsForm` (`start`, `address`, `saved`; `request` shapes what is sent, `settled` what stands there afterwards, `refused` says a notice). Forms with a secret or in steps keep `useForm` |
| A request whose answer or error is shown in place | `useRequest` from `@/http/useRequest` (`result`, `error`, `busy`, `run`, `reset`; only the newest counts). It is for what no visit can answer, such as a secret shown once. An error that only passes by is `notifyFailure` |
| Focus that follows the keys, a moved row or an element that is drawn later | `useFocusKeys(holder)` from `ui/focus`; what can take it carries `data-focus`. `focus` goes there as soon as it stands, `follow` only when the focus was lost; a person who went on is not called back |
| Arrow keys | `vertical` and `sideways` from `ui/keys` for the step, `around` for lists without an end, `amongAll` for a row of tabs, `gridKeys` for a grid of buttons. Keys for a page are `useHotkeys`, `useKeyMap` and `useRegisterHotkeys` from `ui/hotkeys` |
| Dragging | What lies in a row or a column (tree, list, board, files) uses the drag of the browser; `useFingerDrag(holder)` from `ui/drag` tells the same events for a finger that holds. Shapes on a surface (timeline, graph) use `usePointerDrag`. The calendar has its own machine in `ui/schedule` |
| A bordered surface with a table, a list or text | `Card` (`flush` without padding, `footer` for paging) |
| A titled part of a page | `Section` (`framed`, `collapsible`, `divided`) |
| A removable, clickable or counted label | `TagChip`; `Tag` and `StatusChip` only show something. All three share one shape in `ui/kit/chip.ts` |
| Choose one file from the computer | `FileButton` (`variant` is `outlined` or `icon`); `FilePicker` alone when a menu entry opens it |

Also in `ui/kit`: `GridPicker`, `Stepper`, `ColorPicker`.

## Components

The props a page needs. The type in the file of a component names all of them.

| Area | Component | Props |
| --- | --- | --- |
| Buttons | `Button` | `variant` (one of `filled`, `outlined`, `text`, `quiet`, `neutral`, `tonal`, `danger`, `raised`, `fab`, `name`, `field`), `tone` (`default`, `muted`, `accent`, `danger`), `icon`, `endIcon`, `compact`, `large`, `block`, `square`, `wrap`, `flush`, `align`, `href`, `download`, `target`, and every button prop |
| | `IconButton` | `icon`, `label`, `shortcut`, `small`, `filled`, `tone` (`default`, `accent`, `solid`, `standing`, `favorite`), `count`, `dot`, `tip`, `tipAlign` |
| | `IconLink` | `href`, `icon`, `label`, `download`, `target` |
| | `Tip` | `label`, `side`, `align`, `children` |
| | `RowButton` | every button prop |
| | `ToolbarButton` | `icon`, `label`, `shortcut`, `pressed`, `menu`, `text`, `width` |
| | `SplitAction` | `icon`, `label`, `disabled`, `onClick`, `entries` |
| | `RoundAction` | `icon`, `label`; the main action of a page on a phone. A scrolling list takes `ROUND_ACTION_ROOM` for the room below its last row |
| | `StarButton`, `SortButton`, `ExpandButton` | One button per state that apps share: favourite, sorted column, open row |
| Dialogs | `Dialog` | `open` (true when left out), `onClose`, `title`, `description`, `cross` (`close`, `cancel`), `width`, `confirm` (`label`, `run`, `disabled`, `danger`: draws Cancel and the one button) or `actions` for any other buttons, `children` |
| | `DialogActions` | `secondary`, `children`; the buttons inside a form of a dialog |
| | `FormDialog` | `title`, `description`, `submit`, `ready` (false while something is missing), `done` (the notice after saving), `action`, `method`, `transform`, `only` (the props the answer brings), `secondary`, `width`, `onClose`, `children(error)`. Asks for a few fields and saves them with one Inertia visit; an error of the server stands at its field, any other above the buttons. Call `error(name)` while drawing the children, not inside a component of theirs |
| | `FullscreenDialog` | `label`, `onClose`, `onKeyDown`, `children` |
| Popups | `Popover` | `trigger`, `anchor` (an element) or `target` (an element, a rectangle or a point), `open`, `onOpenChange`, `side`, `align`, `size` (`fit`, `match`, `narrow`, `menu`, `panel`, `wide`), `padding` (`none`, `list`, `normal`, `roomy`), `focus` (`move`, `keep`, `panel`), `restoreFocus`, `role`, `label` |
| In place | `InlineConfirm` | `title`, `description`, `confirmLabel`, `danger`, `busy`, `onConfirm`, `onCancel` |
| | `ConfirmRow` | the same with `columns`, as a row of a table |
| | `NameField` | `label`, `initial`, `placeholder`, `icon`, `selectTo`, `creates`, `problem`, `waiting`, `saveLabel`, `onSave` (returns the text of an error), `onCancel` |
| Tabs | `Tabs` | `value`, `tabs`, `onChange`, `label`, `height` (`dense`, `row`, `toolbar`, `fill`), `divided`, `stretch`, `fill`, `leading`, `renderTab`, `children` |
| Chosen rows | `SelectionBar` | `count`, `total`, `actions` (`id`, `shown`, `entry` for the menu when there is no room, `stays`), `rest`, `onAll`, `onClear`; the same bar in Files and in apps |
| An emoji | `EmojiPicker` | `trigger`, `open`, `onOpenChange`, `onChoose`; the one picker for pages, apps and surfaces, its signs and search words in `ui/emoji/signs.ts` |
| Menus | `Menu` | `trigger`, `entries`, `align`, `side`, `open`, `onOpenChange`, `restoreFocus` |
| | `ContextMenu` | `children`, `entries`, `onOpen`, `disabled` |
| | Menu entry | an item, a separator, a heading or a node. An item takes `label`, `icon`, `description`, `shortcut`, `checked`, `selected`, `danger`, `disabled`, `submenu`, `onHighlight` and `onSelect` |
| Fields | `TextField` | `label` (shown above the field), `error`, `helper`, `trailing`, `filled`, `line` (label and value in one line above a thin rule, for the head of a letter), and every input prop |
| | `FieldRow` | `action`, `children`. A field and the button that belongs to it, on one line |
| | `SelectField` | `label`, `value`, `defaultValue`, `name`, `disabled`, `onChange`, `children` as `<option>` |
| | `Select` | `label`, `value`, `options`, `onChange`, `onHighlight`, `width`, `field`, `pill`, `property` |
| | `Switch` | `checked`, `onChange`, `label`, `disabled` |
| | `Checkbox` | `label`, `checked`, `defaultChecked`, `onChange`, `name`, `disabled` |
| | `SearchField` | `label`, `placeholder`, `value`, `onChange`, `onClear`, `onSubmit`, `inputRef`, `inputProps`, `maxWidth`, `squareBottom`, `trailing` |
| | `BarField` | `placeholder`, `value`, `onChange`, `onEnter`, `onEverywhere`, `filter` (`label`, `press`), `entries` (`id`, `label`, `icon`, `keys`, `run`); the search of a page in the top bar |
| | `InlineInput` | `variant` (one of `plain`, `outlined`, `title`, `filled`), `multiline`, `width`, `height` |
| | `DateField` | `plain`, `placeholder`, `label`, `value`, `onChange`, `openLabel`, `min`, `error`, `disabled` |
| Layout | `Page` | `title`, `lead`, `leading`, `actions`, `readable`. The full width of the content area, so every page reaches the right edge; `readable` keeps a page of text narrow |
| | `PageHead` | `title`, `leading`, `actions`, `children`. The heading of the content: no surface, no line, scrolls away; then the top bar shows the title |
| | `NavItem` | `href`, `icon`, `label`, `active`, `drop`, `prefetch`, `count`, `strong`, `trailing`; inside `InStrip` it draws itself as an icon with a word below |
| | `NavSection` | `title`, `action`, `children` |
| | `ribbon/Ribbon` | `wiring` (values, command, preview), `label`, `tabs`, `file`; the commands of an editor, told as data |
| | `fileBar/FileRow` | `file` (icon, back, start, end, press and a store of title, status and values), `phone`, `field`, `lens`, `rest`, `children`; the row of the top bar while a file is open, told as data |
| | `KindIcon` | `kind`, `size`; the one icon of a type of file, in the top bar, Files, the New menu and search |
| | `FilePicture` | `src`, `name`, `large`; the picture of a file, or the icon of its type when there is none |
| | `UploadCorner` | `label`, `children`; the place in the corner where running uploads stand |
| | `TabLinks` | `tabs` (each an `id`, `label` and `href`), `active`, `label` |
| | `Properties` and `Property` | `Property` takes `label` and `children` |
| | `Section` | `title`, `hint`, `actions`, `children`, `className` |
| Identity | `Avatar` | `name`, `size`, `label` |
| | `AvatarButton` | `name`, `id`, `size`, `label` |
| | `Icon` | `icon` (a Lucide icon), `size`, `filled`, `className` |
| Messages | `PeopleField` | `label`, `value` (entries of `id`, `title`, `description`, `typed`, `invalid`), `onChange`, `found` (`query`, `people`), `onSearch(query)` (after 200 ms), `picture(entry)`, `suggestedOnly`, `line`. One chip each, suggestions under the field, several addresses pasted at once |
| | `Dock`, `DockWindow` | `title`, `size` (`small`, `normal`, `large`), `onSize`, `onClose`, `note`, `takesFocus`, `footer`, `children`. Windows stand side by side at the lower edge; on a phone an open one fills the screen. Small keeps the content, Escape makes it smaller and never closes |
| Signals | `Dot` | `signal`, `small` |
| | `SignalIcon` | `signal`, `label`, `children` |
| | `Tag` | `signal`, `icon`, `strong` |
| | `StatusChip` | `label`, `signal`, `tone`, `icon`, `href`, `title` |
| | `TagChip` | `label`, `selected`, `onClick`, `onDelete` |
| | `ToggleChip` | `label`, `pressed`, `onChange` |
| | `FilterChip` | `label`, `value`, `entries`, `onClear` |

The signal helpers in `ui/theme/signal` are `signalOf` and `AVATAR_SIGNALS`; `SIGNAL_BG`, `SIGNAL_TEXT` and `SIGNAL_TINT` give the classes of a signal.

## As few popups as possible

A window over the page hides what the question is about. Take the first line that fits:

1. **Do it and offer undo.** Moving to the trash, renaming, archiving: `notify` with an action.
2. **Edit in place.** One name, one address, one label: `NameField` where the result appears. Enter saves, Escape cancels, an error stays at the field.
3. **Ask in place.** What cannot be undone: `InlineConfirm` where the thing is. The focus starts on Cancel.
4. **Choose from a menu.** A few known targets: a submenu instead of a window with a list.
5. **Open a side panel.** Longer forms: `Drawer` or `ResizablePane`, so that the page stays visible.
6. **Open a dialog** only for a task of its own with several steps or fields (sharing, moving to a folder), or for a security check.

`window.prompt`, `window.confirm` and a dialog on top of a dialog are never used.

## Rich text

`RichText` from `@/ui/RichText` takes plain data and callbacks only, so a page without DOM access can drive it.

| Prop | Meaning |
| --- | --- |
| `value`, `onChange` | The document as JSON, `null` when empty. A value that comes back late never overwrites newer typing; any other new value replaces the text without an undo step |
| `readOnly` | Shows the text without tools |
| `mentions`, `onSearchMentions` | People `{ id, name }` to offer after `@`; with the callback the app searches, without it the list is filtered |
| `images`, `onUpload` | `{ src, url }` says where the picture with the reference `src` is loaded from: a path of this server, a `blob:` address or an embedded picture. `onUpload(file)` stores a PNG, JPEG, GIF or WebP file of up to 10 MB and answers with `{ src }` |

The schema is `server/resources/js/ui/RichText/document/schema.ts`, the limits are in `limits.ts` beside it, such as 32 levels, 1,000 entries of a list and 5,000 cells of a table. A document outside them is not shown but named. The whole document has at most 230 KB (`DOCUMENT_BYTES` of the SDK); an edit beyond that is refused.

## Components for plugins

`ScheduleGrid`, `AccessDialog` and `SortableTree` take plain data and callbacks: no class, no style, no ref, no HTML and no function that returns text. A page without access to the DOM can therefore describe them. Their own words they read themselves.

`server/resources/dev/components.html` shows all three with data of its own. In `server/`, `pnpm build:gallery` builds it, `pnpm exec vite preview -c vite.gallery.config.ts` serves it at `/components.html` (`?theme=dark`, `?lang=de`), and `server/resources/e2e/components.spec.ts` drives it.

## Content security policy

Pages run with `style-src 'self' 'nonce-…'`. A library that injects `<style>` elements gets the nonce from `ui/dom/csp.ts` (`__webpack_nonce__`, read by Radix scroll lock) or a build plugin removes the injection (`server/scripts/sonnerStylesheet.ts`). Never add `'unsafe-inline'` to `style-src`; `server/resources/e2e/quality.spec.ts` fails on an inline script that violates the policy.
