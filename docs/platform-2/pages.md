# Pages of plugins

Status: pages of installed plugins run on the server.

An author writes React with the components of a.cloud. The code runs in a worker without network, storage, document or session. It describes a tree of components; the core checks the tree and draws it with its own components. Pages therefore look and behave like the core, in dark mode, on phones and with a screen reader, and change together with it.

## Decisions

| Question | Decision |
| --- | --- |
| Where does code of a plugin run? | Only in a worker with an opaque origin and no network. Never in the shell, never as a worker of the core's origin, regardless of who signed it |
| Do official plugins get more? | No. A page that needs more shows what is missing in `ui`; that is added there for everyone |
| How do data and changes flow? | Inertia. The handler returns props, a change is an Inertia visit the core makes on the plugin's own path |
| Interface to the handler | `acloud:page`, separate from `acloud:http`, which stays for APIs and webhooks |
| Rendering | A small own renderer on `react-reconciler`. Remote DOM was rejected: 88 KB gzip against 46 KB, start of the worker 37 ms against 23 ms, and it needed shims for React 19 to run in a worker |
| Entry point of a bundle | The bundle calls `definePlugin({ views, messages })`. It exports nothing |
| Name, icon and navigation | Declared in the manifest (`name`, `icon`, `nav` with label, icon and path). The shell draws them without starting the plugin. Icons are names from a fixed list, paths are inside the plugin |
| Forms and paths | Errors of a form come from the reply to its visit. Paths such as `/` are relative to the plugin |
| Dialogs | The person can always close one, also when the plugin keeps it open. It may appear again with the next update of the plugin |
| Long lists | The core draws only what is in view. Items keep their position and the size of the list for screen readers |
| Own CSS, HTML, or libraries that touch the document | Only inside a surface. A missing component still goes into `ui` |
| Free drawing area | A surface, see below |
| Panels in other apps | The owner declares the place, the administrator approves each contribution |
| Pages without sign-in | Same model, anonymous caller, stricter limits, approved per route |
| Worker per plugin or per instance | Per plugin and tab. Contributions in different apps receive only an opaque reference |
| Editors | A surface draws the document and takes the input; menus, dialogs and navigation around it are components |
| Versions | One version of the component contract. Within a major version it only grows, checked by `xtask` |
| Where do the components come from? | The package `@a-cloud/ui` of the SDK repository is the only source. The core depends on it as `server/vendor/a-cloud-ui-<version>.tgz`, made with `pnpm pack` there and pinned by the lockfile, until the package is published |

## No fallback in the frame

Page code of a plugin never runs in the document of the isolated frame. Tested there, WebRTC sent UDP to an outside server and preconnect or prefetch opened TCP connections in Chromium and WebKit; Firefox showed nothing, which does not prove it is safe. If a browser family does not start a worker inside the frame, plugin pages are limited to component trees made on the server. Loading plugin code into the shell is not a fallback either.

## Live reload

A page names the things it shows with `show(view).watch(subject, props)`. When `live::changed(subject)` commits, the open page loads only those props again, without a reload of the page; no props named means all of its data.

- The server sends the names of props, never a value. The reload is an ordinary visit, so the handler answers with the rights of the person.
- Before each message the person must still be allowed to open the plugin. A subject that is a registered resource also needs a right of the person on it. A subject that is not registered, such as a list, only needs the plugin.
- The address of the stream is signed for one person and names exactly what the handler watched. It ends after an hour; the stream after five minutes, and the browser connects again and loads the watched props once, so nothing is missed.
- Changes within 200 ms are one message, and changes that arrive during a reload are one further reload.
- Server sent events over PostgreSQL `NOTIFY`, so it works with several servers. At most 20 subjects a page.

## Surfaces

A surface is the part of a page a plugin draws itself: an editor, a canvas, a viewer, a map. `Surface` names one of the `surfaces` of `page.json`; its script and everything it loads are files of `assets/`.

| Question | Decision | Reason |
| --- | --- | --- |
| Where does it run? | A frame with `sandbox="allow-scripts allow-modals allow-forms"`, so an opaque origin, with a DOM of its own | Selection, input methods, clipboard and screen readers work without being rebuilt. Forms raise their `submit` event, `form-action 'none'` keeps every one of them from being sent |
| Policy | Set by the server on the document: `default-src 'none'`, scripts, styles, fonts, images and requests only from the asset path of this plugin version, workers only from `blob:`, no frames, forms or base | One version of one plugin, nothing else |
| `strict-dynamic` | Not used | WebKit fetched an external dynamic import before refusing it |
| WebRTC, WebTransport, `alert`, `confirm`, `prompt` | Removed by one line the server puts before the document script and every script asset | CSP cannot block WebRTC in all engines, and a child frame can load asset scripts without the start script |
| Right to have one | `acloud:surface`, granted by an administrator | See the limit below |
| Messages | Over a `MessagePort`: the `data` property and theme in, `send`/`onMessage` with the page code, `read` of the files the element names, `upload`. At most 200 per second and 256 000 characters each, a message of another shape closes the surface | Drawing and typing need no message at all |
| Leaving | A second load of the frame closes the surface | The page of the shell refuses other origins with `default-src 'self'` |
| A frame that does not answer | The start script answers at once. After a second without an answer the page asks for the document itself: 401 leads to the sign-in, or, while somebody has unsaved work on the page, says so and opens the page on a new tab, which leads to the sign-in and back; 404 says that the app was updated and offers to reload the page, which asks first while somebody has unsaved work; anything else ends the surface with a button to load it again | The frame cannot be read, and a refused document looks like one that still loads |
| Shortcuts | The global ones of the shell are forwarded from the surface | Command palette works from inside an editor |
| Somebody writes in it | The start script says `writing`, at most once a second, on input, compositions, paste and keys that write, also when the script of the plugin cancels them; and `left` when the field is left. Never what was written | An update of the app waits for it as for a field: until it is left, however long nobody writes. The frame is not trusted: the shell believes it only while the keyboard is in the frame, and sees for itself when it has gone elsewhere |

### Reach of a surface

| What | How | Refused when |
| --- | --- | --- |
| The keyboard goes into it | `autoFocus`, or `focus()` of `useSurface`; the script hears `onFocus` and focuses its own field | A dialog is open that does not hold it, the person is in a field outside its page, or entered a field after their last click, Enter or shortcut |
| Height | `height="fill"`: as the only element of a page without `AppHeader` it takes the page, without header, padding or scroll bar; in a filled page it takes the height left; elsewhere the usual height | |
| `surface.open(address)` | The shell opens `https:`, `mailto:` or `tel:` with `noopener noreferrer`, at most 2000 characters | No click or key press in the surface |
| `surface.download(name, blob?)` | The shell saves one of the `files` the element names, or the bytes of `blob` under `name` | No click or key press in the surface, or without `blob` a name the element does not give |
| `surface.menu`, `surface.emoji`, `surface.dialog` | The shell draws them above the page and answers the surface | No click or key press in the surface and no grant, see below |

The click is proved twice. In the frame, the start script reads the browser's user activation with functions it kept before the plugin's script ran, so the script cannot claim one; a click in the shell activates no frame. In the shell, the activation is still there and the focus is in that frame. A hostile surface can put what it was handed into an `https:` address it opens after a click; this is why opening needs one.

A person who takes longer than a click lasts to fill a dialog could never be told what is wrong with it. So the shell keeps a grant for one more menu, dialog or choice of an emoji. It arises when the person confirms one of this surface; leaving it grants nothing. It also arises when the person presses something of the app in the page and the handler of that press sends a message to the surface; a message of a timer, a visit or another surface carries none, and neither does a shortcut the surface told. The grant lives in the shell, only for this surface, for 5 seconds. The first question uses it up, also a refused one, and it ends when the window is hidden. It never opens an address, saves a file or does anything else that needs a click in the frame.

The Firefox project of the plugin browser tests runs without tracing: Playwright's trace recorder gives a sandboxed frame user activation on every action there, so the click gate cannot be tested with it. In Chromium every look into the frame counts as a click there too: a test of a refusal waits first and looks afterwards.

### Assets

Everything a surface loads is a file of `assets/`; `surface.assets` is the address of that folder.

| Question | Decision | Reason |
| --- | --- | --- |
| Address | `/plugin-assets/{plugin}/{digest}/{variant}/{path}`, the digest over the asset files of the version | Immutable, cached for a year, and another version has another address |
| After an update | The bundle, the surfaces and the files of an edition stay reachable for 7 days after it was replaced, at most the last 20 editions of an app, and the clean-up keeps them just as long. The document of a surface carries a pass of its person in the folder of the assets, because the frame sends no cookie; the right to open the app is asked anew for every file. A rollback, a lower version, an app that was switched off, stopped in an emergency or removed, or a maker no longer trusted ends it at once, also when a newer edition runs later. Whether an edition is still allowed is asked in one place, the view `plugin_component_reachable_editions` | A page that waits with an update still asks for files of its own edition. A page with something unsaved waits without a limit, so a tab that was left open for days needs them too |
| Compression | Brotli once for each content: a later version or another app with the same file takes over what is stored. New files are compressed side by side on half of the cores, so that the server keeps answering. A version from `acloud-plugin dev` is stored as it is: its next one follows in seconds. Served when the browser accepts it; images, `woff` and files under 1 KiB as they are. The page itself is stored with Brotli and gzip in the same step, before the new version is switched on | No work per request, and nobody waits for it after an update or a restart |
| WebAssembly | Served as `application/wasm` | `compileStreaming` and `instantiateStreaming` work |
| Workers | `fetch` the script and start it from a `blob:` address | The frame has an opaque origin, so no worker script loads from a URL |
| Limits | 32 MiB per asset, 128 MiB of assets together with the files of `package_files`, 48 MiB for everything else, 2048 files, 64 MiB compressed package | An office or PDF engine with its fonts fits; sizes are checked on the header of each entry while the package is unpacked |
| End | Removed with the version; the blobs are swept | |

The first load is bounded as before: an asset costs nothing until a surface asks for it.

Limit: a surface cannot be sealed off from the network completely. Chromium sends `<link rel=prefetch>` and WebKit opens a connection for `preconnect` although the policy forbids the request. A hostile plugin with this right can therefore tell another server what is opened in it. It cannot read the a.cloud page, its cookies or storage, another plugin, or anything the page code does not hand to it. This is why the right is granted by an administrator and says so.

Firefox refuses a navigation out of a surface without a new load, so the surface stays as it is.

Measured on 2026-12-23 with the mock server on one Mac under load, Chromium / Firefox / WebKit: first picture of a surface 70 / 476 / 68 ms after the frame was made, key press to drawn frame (two animation frames) median 21 / 10 / 24 ms, worst 63 / 25 / 45 ms.

### Keeping something on the device

`surface.store` keeps bytes on the device of a person: `get(names)`, `keys(prefix)`, `change({ put, delete })` all or nothing and answered once it is durable (`durability: 'strict'`), `lock(name, work)` for one tab at a time, `clear()`, and `beforeSignOut(sentence)`. A refusal is an error with a `code`: `invalid`, `too-large`, `full`, `emptied`, `unavailable`, `ended`, `damaged`. The frame has no storage; the shell keeps the store in IndexedDB (`acloud-device`), in `server/resources/js/remote/host/device`, loaded at the first call.

| Question | Decision | Reason |
| --- | --- | --- |
| Whose store | The shell takes the person from the page the server delivered and the app from the surface it drew. The server confirms both at the first call of a page and again after a minute, when the store is used | No message has a place for a person or an app; more fields than expected are refused |
| Permission | The author writes `[device]` and `keeps = true` in `plugin.toml`, which becomes the right `acloud:device-store`: "Keep data on the devices of people". The server answers `denied` without it, and the surface hears `unavailable` | Default deny, and the administrator reads it before the installation |
| Encryption | AES-GCM of WebCrypto, one key for each store that cannot be exported, a fresh random IV for each value; person, app, edition of the store and name are bound to the value | A value copied elsewhere cannot be read, one put under another name or place is `damaged` |
| Two tabs | Changes of one store happen one after the other under a Web Lock that ends with the page | Two tabs are one device |
| Little waiting inside a transaction | A transaction places all its requests at once and commits. Only settling reads and then writes in one, so that a store changed meanwhile is left alone | A tab that hangs cannot hold up a sign-out for longer than five seconds |
| New or emptied | A cookie for each store (`acloud_kept_<person>_<app>`) says that there was one. A cookie without a store is `emptied`, and only `clear()` begins anew | A store the browser threw away must not look new |
| No server | The first call of a page needs it, otherwise `unavailable`. Later ones do not | Only the server knows whether the sign-in still counts |

| Limit | | Reason |
| --- | --- | --- |
| Name | 200 characters, whole Unicode | Lone surrogates would fall together in the bound data |
| Value, one change | 1 MiB, 16 MiB | Each is copied and sealed in memory |
| Store | 64 MiB, 50,000 values | One app must not use up what the browser gives the whole site |
| Locks | 32 for each surface | |
| After a refusal, and between two `clear()` | five seconds for each person and app: the same answer, or a wait | One app must not use up the tries of the others at the server |
| Sentence before sign-out | 200 characters, one line, no control or direction characters | It stands in a dialog of the shell |

A store is emptied only for something said on purpose. Everything else, and everything unknown, closes it until the same person signs in again.

| What happens | The store |
| --- | --- |
| Sign-out in this browser | Emptied: all stores of the person, their keys and cookies go in one transaction, after the server confirmed and before the sign-in page. Other tabs hear `ended`. If it takes longer than five seconds the page goes on, and the sign-in page tries again before it is drawn |
| The person ends this sign-in, or all others, on their account page | Emptied when a page opens next |
| The account is deleted for good | Emptied when a page opens next. While the account can still be restored: kept |
| App removed, also when its data on the server is kept | Not reachable, emptied when a page opens next. The dialog of the administrator says so |
| Permission withdrawn, or the app set back to a version that does not ask for it | Kept, closed. Opens again with the permission |
| App removed and installed again | Emptied: the moment of the installation differs |
| Session ran out | Kept, closed |
| Password changed or reset, second factor reset, role changed, account disabled | Kept, closed |
| Sessions ended by an administrator or by the identity provider | Kept, closed |
| A backup was restored, or the server does not know the sign-in | Kept, closed |
| Another person signs in | Kept, closed. They have their own store; tabs of the earlier person hear `ended` |
| App switched off, or not allowed in this network | Kept, closed |
| App updated | Kept |

The server writes down what was ended on purpose, in the transaction that ends it: `ended_sign_ins` holds a hash of the mark, the person and the time for 400 days and is swept with the other old rows. Every other end of a sign-in is written down too, but counts only once the account is gone for good. At every settling the page binds the stores of the signed-in person to the sign-in of now, in the same transaction, so ending an old one never empties a store in use.

Before a sign-out the shell asks once, for all apps together, with one line of each that gave a sentence and whose store holds something. The shell keeps the sentence, so it is there without a page of the app and no app can hold the question up. "Sign out anyway" works at once. If the question cannot be read or loaded within a second, the sign-out goes on without it.

Left open: a device that opens no page within 400 days of a deliberate end keeps its store, closed. A store bound to a sign-in that was ended before a page could bind it to the new one is emptied. After a change of the own password the stores are bound to the new sign-in when the next page is loaded; ended from elsewhere before that, they are kept. An administrator who ends sessions cannot empty devices yet.

What it does not protect from:

- Whoever controls the unlocked browser profile, an extension with access to the page, or the server that delivers the page can read everything. The key lies beside the values and only cannot be exported by a script.
- Names, sizes, the sentence before sign-out and the existence of a store are not encrypted. The developer tools show them to the next person at this browser.
- An old value put back under its own name is not noticed. Deleting does not scrub the disk.
- When cookies go too (all site data deleted, a private window closed, Safari after seven days without a visit), "emptied" cannot be told from "never used".
- What an app already read stays in the memory of its frame until the page is closed.

Measured on 2026-12-28 with the mock server on one Mac under heavy load, Chromium, values of 1 kB, median / 95th percentile of 40: `change` with 1 value 1.9 / 9.8 ms, 20 values 4.3 / 12.1 ms, 200 values 31 / 51 ms, `get` of 200 values 18 / 35 ms, the first call of a page 12 ms.

It works only over https or on `localhost`; elsewhere browsers have no WebCrypto, and the store is `unavailable`. It is `unavailable` as well in a browser that does not keep a key which cannot be exported, and then nothing stays behind.

### Shared fonts

The core ships open fonts once, so that no plugin packs its own copy and every surface breaks lines the same way.

```js
const list = await surface.fontList() // [{ family, weight, style, license }]
const parts = await surface.font('Carlito', 400, 'normal', 'Grüße') // [{ unicodeRange, bytes }] or null
for (const { unicodeRange, bytes } of parts ?? []) document.fonts.add(await new FontFace('Carlito', bytes, { unicodeRange }).load())
```

A face comes in one part per script. With the text as the fourth argument only the parts that write it are sent; without it all parts are. A weight inside the range of a variable face finds it. The page fetches the files from its own build and hands the bytes over, so the policy of the surface stays as it is. The bytes are WOFF2: `FontFace` takes them as they are, an engine that needs the tables of the font unpacks WOFF2 itself.

| Family | Kind | Weights | Licence |
| --- | --- | --- | --- |
| Arimo (metrics of Arial) | sans-serif | 400, 700 | OFL-1.1 |
| Caladea (metrics of Cambria) | serif | 400, 700 | OFL-1.1 |
| Carlito (metrics of Calibri) | sans-serif | 400, 700 | OFL-1.1 |
| Cousine (metrics of Courier New) | monospace | 400, 700 | OFL-1.1 |
| Tinos (metrics of Times New Roman) | serif | 400, 700 | OFL-1.1 |
| Caveat, Dancing Script | handwriting | 400 to 700 | OFL-1.1 |
| Crimson Pro, EB Garamond, Libre Baskerville, Lora, Merriweather, Playfair Display, Source Serif 4 | serif | variable | OFL-1.1 |
| Roboto Slab | serif, upright only | variable | Apache-2.0 |
| DM Sans, Inter, Manrope, Montserrat, Nunito, Open Sans, Oswald, Raleway, Roboto, Source Sans 3, Space Grotesk, Work Sans | sans-serif | variable | OFL-1.1 |
| JetBrains Mono, Roboto Mono, Source Code Pro | monospace | variable | OFL-1.1 |

Italics come with every family except Caveat, Dancing Script, Manrope, Oswald, Roboto Slab and Space Grotesk. Each licence text is part of the build, next to the addresses of the files. The list is the packages `@fontsource/*` and `@fontsource-variable/*` of the server; a test fails when one has no open licence text. Chinese, Japanese and Korean are not included.

## Live rooms

A live room is one subject that several people work on at once: an ordered log of operations, a snapshot, who is there and short signals. The server never looks into operations or snapshots.

```toml
[[resources]]
kind = "page"
actions = ["view", "edit"]
live = { read = "view", write = "edit" }
```

The kind `file` needs no declaration: the file must be given to the plugin, reading needs the person's right to read it and writing the right to change it.

| Question | Decision | Reason |
| --- | --- | --- |
| Connection | The one event stream of the page, shared with `watch`; joins and writes are `POST /apps/{plugin}/live/{kind}/{id}/{join,ops,presence,signal,snapshot,leave}` | A browser holds six connections per origin over HTTP/1.1 |
| Hidden tabs | A tab in a room keeps its stream and its seat; any other tab closes its stream and catches up when seen | Who only looks at another window is still there. Six tabs with a stream on HTTP/1.1 take all connections and the seventh waits: an accepted limit, serve HTTP/2 (TLS through the proxy of `deploy`), which has none |
| Who is there | A closed window leaves at once. While somebody else is in the room the server asks over the stream every 20 seconds (`ask`) and the page answers with `presence` without a state; after 45 seconds without a sign the seat goes, at the next look ten seconds later at most. A page that finds its seat gone joins again | A line that dies silently looks open to the server. The question comes from the server because timers of a hidden tab are slowed |
| Order | One version counter per room under a row lock; `ops` names the version it was written on and is `behind` otherwise; a batch id makes a resend harmless | Central order, as collaborative editors expect |
| Late join | Operations after `after`, or the snapshot and what follows it. An `after` beyond the version, as after `clear`, gets the whole state; versions never go back while the room exists | |
| Seeding | Raises the version by one and tells everyone, so whoever has the empty state is behind | Nobody keeps a text without the seed |
| Sending again | A batch keeps its name until it is answered; operations carry it, so a client knows its own | A lost answer adds nothing twice |
| Snapshot | Accepted only for `snapshot version < version <= current`; the earlier one and its operations are kept for 24 hours, then the hourly clean-up deletes them, so nothing that was removed from the text stays behind; it is recorded who wrote it | A faulty client cannot destroy text |
| Plugin update | The join carries the code version of the page; when another version is active the room closes with `updated`. The old page may still write while nobody of the new version is there | Two editor versions never write into one document |
| Reload in the moment of an update | Chromium withdraws its own question about unsaved words when a sandbox frame was added a few dozen milliseconds before, and stays on the page. No word is lost, the person reloads once more | Behaviour of the browser. Taking frames away while somebody leaves would risk more than it saves |
| Rights | Checked at each write, at once when rights, shares, people or plugins change, and every second without a notice. `closed` says `revoked`, `rights` says whether writing is still allowed | Losing access stops reading within 4 seconds, usually within half a second, also when a share expires or the server loses the database (`fast-calls.md`) |
| Two servers | Operations and members in PostgreSQL, `NOTIFY` wakes the streams | |
| Storage | Counts into the 5 GiB of the plugin, is in the backup, goes with the resource and with uninstalling | |

Limits: 100 operations and 64 KB per batch, presence 2 KB, a signal 4 KB, a snapshot 8 MB, 10 000 operations or 8 MB since the last snapshot (then `full`), 100 members in a room and 8 of them the same person, 32 rooms in one stream, 256 rooms for one person, 8,000 on one server (beyond that a join is answered with 429 or closed with `full`), 1800 writes a minute per person.

The plugin itself reads with `acloud:platform/live`: `read(about)` gives the version, the snapshot and who wrote it, `seed(about, snapshot)` fills an empty room, `revert` puts back the earlier snapshot and `clear` empties it. They need the person's right in the room and take effect at once, not with a transaction.

A surface uses `surface.live.join(kind, id, { onSnapshot, onOps, onPresence, onSignal, onClosed })` and gets `send(ops, { after })`, `presence(state)`, `signal(data)`, `snapshot(version, data)` and `leave()`; `onRights(write)` tells when writing is withdrawn or given back. Operations and snapshots are strings.

Name each batch yourself. A batch sent without a name takes the name of the last unanswered one when its operations are equal, so two different but equal batches (the same letter typed twice) would count as one: whoever does not name them has to repeat the unanswered batch and have it answered before sending the next.

The server keeps the name of a batch as long as its operations: until a snapshot and the day the earlier one is kept have passed. A client that gets the whole state back instead of operations cannot know whether a batch of its own without answer is already in it. It must not send it again blindly: it merges its changes into the state in a way where merging twice has no effect (a CRDT, or changes keyed by their own identity), or it asks the person.

Measured on 2026-12-23, two instances on one Mac under load, debug build: 20 members, 100 batches in 1.25 s, from the write to the last member median 12 ms, p95 20 ms.

A room whose thing does not decide alone, such as a wiki page that its space and its restrictions govern, has a kind that declares `live = "guarded"` and takes a guard: `guard(about, read, write)` names rights on registered things of the plugin in lists. Who holds one right of every list in `read` may enter, and writes if the same holds for every list in `write`; the shares of the room's own thing open nothing. Saying a guard again replaces it. Only a person who may share the room's thing can say it, a job cannot. It is removed with its thing. At least one and at most 10 lists to enter, at most 10 more to write, 1 to 5 rights in each. Without a guard nobody is in the room. The guard is saved on its own, not together with the plugin's own data: tighten the guard first and then the page, loosen the page first and then the guard, so a plugin that stops in between leaves the room tighter than the page, never wider. A share given or taken, and a new guard, count for open pages within a second.

## Writing together in rich text

`<RichText session={{ kind, id }}>` is all an author writes. Joining, merging (Yjs), cursors, names, avatars and reconnecting are the element's; who may read and write is what the room checks. `value` is only what fills a room that is still empty.

| Question | Answer |
| --- | --- |
| Who saves | The writer with the lowest rank among those present, after two quiet seconds; the next in line takes over when nothing was accepted three seconds later. The server accepts one snapshot per version, so one person's `onSave` (or `onChange`) gets the document, once |
| Outside changes | A plugin that changes the document other than through the editor calls `live::clear` (or `Resource::live().clear()`): open editors start again from `value` |
| Someone who only reads | Sees changes and cursors, cannot type, turns writable or back while open. What was typed in the moment the right was withdrawn stays on that screen only and is sent if the right returns |
| Connection lost | Typing goes on; what was typed is sent when the stream is back |
| Undo | Only one's own changes |
| Another member's browser is not trusted | What their operations hold is drawn only if it passes the checks of the document (numbers, `#rrggbb` colours, font names, links). `onSave` gets the document with everything else left out; one that is too large is not handed on and the person is told, the text stays in the room |

Nothing of this is loaded without `session`: with it, one more chunk of 43 kB compressed (Yjs, y-prosemirror and y-protocols, all MIT).

Measured on 2026-12-23, five people on two instances in 450 paragraphs (about 50 pages), one Mac under a load of 40, debug server: own keystroke to own screen median 10 ms, p95 22 ms; to another screen median 182 ms, p95 711 ms; opening the page 1.1 s. `server/resources/e2e/plugin-together.spec.ts` proves typing at once, going offline, undo and withdrawn writing.

## Limits

- Browsers give no memory limit for a worker. A plugin that grows is ended by the time watchdog or by the browser.
- The digest of a bundle is checked with `crypto.subtle`, which exists only over HTTPS and on localhost. Elsewhere plugin pages do not start.
- DNS prefetch cannot be observed by the test. WebTransport was not tried over HTTPS.

## Files

Files: `POST /apps/{plugin}/uploads?name=` stores one file of up to 256 MiB as a blob that belongs to the person and the plugin, 40 files and 512 MiB waiting at most. The body is written to the blob store's own staging folder as it arrives, never held in memory. A visit names up to 20 of them in `X-Plugin-Files`; the plugin finds them in `visit.files` under the upload id and keeps what it wants, the rest is swept after an hour. A file of `page.files` has a signed address for this viewer that ends after an hour. A thumbnail is served as the file itself so far.

A plugin that may change a file of the person can give it a preview picture: `files.set-preview(id, picture, version)` with a blob that holds a PNG or JPEG of at most 1 MiB and 4096 x 4096 points, and the `version` of the file it was drawn from. The picture is decoded and drawn anew in the sandboxed renderer. It is shown wherever Files shows a thumbnail, to whoever may see the file, until the file changes. Where the cloud draws a picture of its own (images, PDF, text), that one stays: an app cannot replace what the cloud shows of a file.

## Targets

- A hostile plugin cannot reach the network, storage, session, other apps or core routes in Chrome, Firefox and Safari's engine.
- Page code with React is at most 100 KB compressed, the core grows by at most 30 KB.
- First view at most 200 ms after the response, later ones at most 30 ms more than a page of the core.
- A key press is visible within 16 ms at the 95th percentile, a board with 300 cards repaints within 100 ms.
- No accessibility findings, usable with the keyboard only, back and deep links work.
- A list with a form takes the author at most 30 lines.

## Opening files

An app with `acloud:platform/files` and a page can open and create Drive files.

```toml
[[opens]]
extensions = ["docx"]
types = ["application/vnd.openxmlformats-officedocument.wordprocessingml.document"]
path = "/open/{file}"
write = true

[[creates]]
extension = "docx"
template = "blank.docx"
names = { en = "Document", de = "Dokument" }
```

`template` is a file in `assets/` of at most 1 MiB. A double click in Files or search opens the file in the person's default app, else in the only app, else it asks. The person's default comes before the administrator's. The click gives the app that one file, writable only if `write = true` and the person may write; only the pages of the core can do this. The grant is listed under Files in apps and is dropped when the file was not opened for 90 days. An app that is switched off or that the person may not open is not offered.

The address in `path` works as a link. When somebody follows it to a file the app was never given for them, the app answers `not-found` or `denied`, as for any number it does not know. The core then looks for itself: is this the declared address of a file of the declared kind, and may this person see and read it from here? Only then the core shows its own page "Open {name} with {app}" instead of the error. The click there is the same consent as in Files, and it opens the address as asked, with its query. Everybody else sees the error of the app.

- The app is asked the same way whether the page appears or not, and its page code hears `failed 404` in both cases. An app that leads to such an address itself leads to this page and gets nothing.
- The button waits 0.7 s and never has the focus, so a double click or Enter meant for the page before does not give a file away.
- An app that draws a page of its own for an unknown file never gets this one. Answer `not-found`.

## A window that keeps running

`<DockWindow keep={{ to: '/timer' }}>` in the `windows` of an app keeps that window, its surfaces and the app's page code alive while the person is in another app. It shrinks to a pill with the title and the app's name. Pressing it leads to `to`, inside the app; the cross emits `close` and ends the app's page code half a second later, whether the app removed the window or not.

The frame is never moved, so nothing in it restarts. One pill per app, three at once, the oldest ends for a fourth. It ends on sign-out, on another person, and when the app is no longer among the person's apps, which the shell asks every thirty seconds while something is kept. A check that fails or lists no app at all is no answer; a minute of those ends what is away. A full load of the document ends it, and the browser asks first while a kept window is open. While away, `visit` answers `{ visit: 'away' }`; `call` works.

## Several apps in one plugin

```toml
[[apps]]
id = "docs"
names = { en = "Documents", de = "Dokumente" }
icon = "note"
path = "/docs"
```

Up to 8 entries. Each has its own entry in the launcher, on the home page and in the palette, in place of the plugin's one entry, and its name is shown while the person is inside `path`. A `[[creates]]` whose extension is opened under `path` has that icon in the New menu. `icon` is a name of the page icons, `path` a path of the page. It stays one install with one set of rights.
