# One interface for every app

Apps are built from finished components in `server/resources/js/ui`. An app decides what is shown, never how a box, row, title or button looks. ESLint enforces it (`server/eslint.config.js`): no raw primitives (`@/ui/shadcn/*`), no own boxes (`rounded-* border`), no own `<h1>` or `<table>`, no arbitrary Tailwind values. When something is missing, add it to `ui` so that every app gets it.

## The frame, the same in every app

| Place | What | How an app fills it |
| --- | --- | --- |
| Top bar, middle | Search of the current app; without one, search everywhere | `<AppSearch … />` from `@/ui/AppSearch`, never a search field of its own elsewhere |
| Top of the sidebar | One create button with the main action of the app; the arrow holds everything else | `useAppPrimary({ label, icon, run })`; more entries with `useContributeNewEntries` |
| Top bar, gear | Settings of the current app | `useAppSettings(open)` |
| First line of the content | Title left, actions right | `Page` for reading and settings pages, `AppHeader` for apps that fill the window |
| Sidebar | Places in the app | `SideList`, `NavItem`, `NavSection` |

There is exactly one filled button per view: the create button, or the confirming button of a form or dialog. Other actions are `outlined`, `text` or icons.

## Content

| Need | Component |
| --- | --- |
| Rows | `List` and `Item` (`plain` inside a card). Title, description, meta, `actions` on hover, `trailing` always visible |
| A table with columns | `TableCard` with `@/ui/Table` |
| Titled group | `Section` (`framed`, `collapsible`) |
| Settings block | `Card` |
| Clickable preview or card | `Tile` in `TileGrid` |
| Nothing there yet | `Empty`, with the action that changes it |
| Side panel, popover, menu, dialog | `Drawer`, `Popover`, `Menu`, `Dialog`, `ConfirmDialog` |
| Entries in time: day, week, month, list | `ScheduleGrid`. Takes plain entries and answers with keys and spans |
| Things inside things that people sort: pages, folders, chapters | `SortableTree`. Arrow keys walk, Shift and arrow keys move, dragging does the same; only the answer of `onMove` changes the order |
| Cutting a square or round part out of a picture | `ImageCropper`. Takes the file, answers with a JPEG data URL |
| Who has access: people, groups, roles, link | `AccessDialog`. Search and changes go out as callbacks, `density="compact"` for small lists |
| Formatted text with lists, tables and images | `RichText`, see below |
| Choosing one value | `SelectField` in forms, `Select` in toolbars, `SegmentedControl` for two to five visible choices |

## Calls

| Need | Component |
| --- | --- |
| Choosing microphone, camera and speakers with a preview | `DevicePreview`. The page keeps the value `{ micOn, camOn, micId, camId, speakerId }` |
| A running call | `CallRoom`. It owns the media, the bar, the people panel, reactions and the keyboard; the page gives a ticket, texts, `side`, `banner` and `actions`; an action names its `places`: `bar`, `more` (the menu), `title` or `alone` (the invitation while nobody else is there). The LiveKit client loads when the call starts |
| Own messages between the people in a call | `data={{ topics }}`, `onData(topic, from, text)` and the command `send(topic, text, reliable)`. `CALL_LIMITS` holds the 2,000 characters and 500 messages; the topic `reaction` is taken |

A page that opens the camera or a call needs the route middleware `needs_media`. Without it the page gets no camera, no microphone and no connection to LiveKit. Moving between pages with and without the flag is a full page load, because a document keeps the headers it was loaded with.

## Rich text

`RichText` from `@/ui/RichText` takes plain data and callbacks only, so a page without DOM access can drive it.

| Prop | Meaning |
| --- | --- |
| `value`, `onChange` | The document as JSON, `null` when empty. A value that comes back late never overwrites newer typing; any other new value replaces the text without an undo step |
| `readOnly` | Shows the text without tools |
| `mentions`, `onSearchMentions` | People `{ id, name }` to offer after `@`; with the callback the app searches, without it the list is filtered |
| `images`, `onUpload` | `{ src, url }` says where the picture with the reference `src` is loaded from: a path of this server, a `blob:` address or an embedded picture. `onUpload(file)` stores a PNG, JPEG, GIF or WebP file of up to 10 MB and answers with `{ src }` |
| `labels` | All texts; `richTextLabels(read)` builds them from a function, `RICH_TEXT_LABELS` lists the keys |

The schema is `document/schema.ts`, the limits are in `document/limits.ts`: 20,000 nodes, 32 levels, 1,000,000 characters. A document outside them is not shown but named, and an edit beyond them is refused.

## Between the apps

`@/features/connect/light` knows what a person, file or topic can lead to. Every app offers the same entries with the same words and icons, so people learn them once:

- `PersonMenu` around every name or avatar: message, call, email, event, add to contacts.
- `useConnect().file(…)`: send by email, share in chat, plan an event, make a ticket.
- `useConnect().topic(…, 'mail')`: turn a mail, message, event, ticket or page into something else.
- `startIn(app, intent)` opens the other app with the form already filled in. The app receives it with `useIntent(app, receive)`.

The target opens ready to confirm: nothing has to be typed again, and nothing is sent before the user confirms.

## Components for plugins

`ScheduleGrid`, `AccessDialog`, `ImageCropper` and `SortableTree` take plain data, texts and callbacks: no class, no style, no ref, no HTML and no function that returns text. A page without access to the DOM can therefore describe them. Texts with a gap are templates such as `'Role of {name}'`.

`resources/dev/components.html` shows all four with data of its own. `pnpm exec vite build -c vite.gallery.config.ts` builds it, `pnpm mock` serves it at `/components` (`?theme=dark`, `?lang=de`), and `resources/e2e/components.spec.ts` drives it.
