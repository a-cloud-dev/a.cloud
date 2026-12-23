# Interfaces of the services

Status: contract fixed for version 1.0.0. The built interfaces are in `crates/platform/wit`. These files replace the table in [services.md](../services.md) as soon as a service is built and move to `crates/platform/wit`.

## Rules for every interface

- All interfaces share `types.error`. `denied`, `not-found` and `unavailable` carry no text, so they tell a plugin nothing about other people's data. The five existing interfaces change to it in one step.
- Ids are opaque text, times are microseconds since 1970 in UTC, structured values are JSON text checked against a size limit.
- Lists are pages with `after` and `limit`, never everything.
- Nothing names the acting person, the plugin or the tenant. The platform knows them from the call; a plugin cannot claim them.
- Every function is allowed only with its grant and is checked against live rights on each call.
- Changes made inside a database transaction of the plugin (`events`, `jobs`, `notifications`, `search`, `live`) take effect when it commits and not at all when it is rolled back. A result that is too large and a statement that is given up on undo the whole transaction: until `rollback`, every statement and `commit` answer `conflict` and nothing is stored.

## Decisions

| Interface | Decision |
| --- | --- |
| `blobs` | A finished upload is valid for this call. `keep` makes it permanent and counts it, `release` gives it back. Ids of other plugins are `not-found`. A blob is 256 MiB at most, one call uploads 512 MiB at most and a plugin keeps 5 GiB at most per tenant; more is `limit` |
| `files` | A plugin sees only what a person chose in the file picker or gave it as a folder, for this plugin and tenant; a number nobody chose is `not-found`, like one that does not exist. Every call checks again: the choice still stands, the person who chose may still read it, and the person acting may too. So one choice widens nobody's rights: whoever has no right of their own on an attachment sees nothing, no name either, as with hidden files in Projects. A plugin therefore stores ids and asks on every view. Without a person (jobs, events) only reading inside given folders. Writing needs a choice with changes allowed, the giving person's right and the acting person's right. `open` gives a blob for this call that cannot be kept, up to 256 MiB, 64 per call. `create` takes a folder and never overwrites; `replace` keeps the old version; a changed `version`, a taken name or a lock is a `conflict`. Neither works inside a transaction |
| Given files and folders | The file picker of the platform says what the plugin gets and offers changes as a separate, unchecked box. The plugin can ask for the picker but never answer it, and an administrator cannot choose a file of somebody else. The person takes a choice back under Account, Files in apps, at once; giving and taking back are audited. The events `file.changed`, `file.removed` and `folder.withdrawn` are not built |
| Thumbnails | A plugin does not make them. `page.files` with `thumbnail` uses those of the core, which are made in its sandbox and cached |
| `events` | Carry the name and what they are about, never content. The subscriber asks the owner, who checks the rights. Subscriptions stand in the manifest, not in code |
| `event-handler`, `job-handler` | An error text means try again later, with growing pauses, then it is shown to the administrator. Handlers can run twice and must cope with it |
| `jobs` | A `key` makes a job unique: the same key replaces the waiting one. Schedules stand in the manifest and call the same handler with empty input |
| `notifications` | `kind` points to texts in the manifest, one per language; `arguments` fill the gaps. The platform drops recipients who may not see `about` and returns how many remain |
| `search` | `about` decides who may find an entry. After an index is lost, the platform reads everything again through `search-source` |
| `live` | Says that something changed. Open pages load again with their own rights |
| `http-client` | Hosts stand in the grant, one approval per host of `capabilities.http`; https on port 443 only, names only, no addresses. Every name is resolved by the core and refused when any answer is private, loopback, link-local or reserved; the connected address and every redirect (at most 5) are checked again. A header can name a secret, filled in only for the host it was set for; on a redirect to another host secrets, `authorization` and `cookie` are dropped. The server at that host sees the secret and can answer with it. Not inside a transaction. 32 requests per call and 600 per minute, 30 s at most (10 s when `timeout-ms` is 0), a request body 32 MiB, an answer 64 MiB, above 256 KiB as a blob. `limit` for time, size and number, `denied` for a refused host or address, `unavailable` when the request fails |
| `secrets` | Can be set, used and removed, never read. `set` names the host the value may be sent to, one of `capabilities.http`; setting again replaces value and host together. Stored sealed per plugin and tenant; names are a-z 0-9 `_ - . :` up to 64, a value is one line up to 4096 bytes, 200 per plugin and tenant. `set` and `remove` belong to the transaction of the plugin |
| `directory` | Finds only people and groups the current person may see |
| `acloud:page` | `input` and `props` are JSON. `only` names the props an Inertia partial reload asks for. The platform makes the Inertia answer, a plugin never writes its headers. `invalid` names fields with their message, the field `""` is the form as a whole. `done` answers without loading anything again, `data` returns a value to the caller |
| Files on a page | `visit.files` are finished uploads; the bytes never pass through the plugin. A component names a file by its `key` in `page.files`; the platform serves it to this viewer only, with safe headers and for a limited time A file of the page is either a blob of the plugin or a Drive entry (`source.file`). The Drive entry is shown in its newest content; every request checks the choice, the viewer's own right and that the plugin still holds `files`, supports ranges and sends the same headers as a blob, `thumbnail` with the core thumbnail. Nothing is copied into the plugin's storage |
| `watch` | The platform checks the right to `about` once more and loads only the props in `only` again. Changes in quick succession become one reload |
| Visitors without an account | Only on routes the manifest names as public and an administrator approved. `identity` answers `anonymous`, `visitor` is a random id the platform keeps per browser session. Rate limits count per visitor |
| `about` in `search` and `notifications` | A list. The reader must be allowed to see every subject in it, otherwise titles of restricted pages would leak. An empty list is `invalid` |
| `directory.lookup` | Names for ids that are already known, at most 200. Unknown and invisible ones are missing in the answer |
| `acloud:shell` | Optional exports: a number for the navigation and entries for the home page. The platform asks all plugins at once with a short time limit. Links such as entries of the New menu or for a person stand in the manifest |
| `render` | Runs in the sandboxed office child of the core. `content` is the document of the component `RichText` |
| Uploads and downloads over HTTP | `acloud:http` changes in place, since nothing is deployed: a request above 256 KiB arrives as a blob, an answer can be the id of a blob |

## Ports to protocols

Status: draft 0.1.0. A port is stable only after its second user. They live in `ports/` as packages of their own, so a change to one does not touch the others.

| Package | What it opens |
| --- | --- |
| `acloud:dav` | Calendars and address books with their objects, sync, sharing, scheduling and alarms |
| `acloud:mail` | Mailboxes and messages, sending, rules at delivery |
| `acloud:matrix` | Rooms, events, media, calls in a room |
| `acloud:media` | Rooms for voice, video and data without Matrix |

- A port writes through the same code as the protocol. ETag, sync token, UID and scheduling stay the task of the native side, the core or a [server service](../core-boundary.md), and a phone sees the change like any other.
- All functions act for the current person with that person's rights. Two exceptions, each a grant of its own: `alarms.due` reads the alarms of everybody, `managed-collections` writes collections that belong to the plugin and that people can only read.
- With the role `busy` the core hides title and details before the plugin sees them.
- Events of encrypted rooms arrive without content. Keys never reach a plugin, and their text reaches neither search nor notifications.
- `join` and `join-call` return a ticket only the component `CallRoom` can redeem. The plugin sees no address, key or media.
- A blob of a port is a reference. Nothing is copied until somebody reads it, so a page can name many pictures at no cost.
- `store.picture` fetches only an address that occurs in that message and only while a person looks at it. Mail needs no access to the internet for it.
- Reading all mail together with `submission.send` can carry mail out of the organisation. The approval names both as one risk. `send` works only in a visit of a person, is audited and limited.
- The core publishes events and `live` changes with subjects of its own, such as `matrix.room`, `mail.mailbox` and `dav.collection`. An app may use them in `about` and `watch`; the core checks the right to them. The manifest says how the app opens a search hit or a notification of such a subject.

## Additions to interfaces that exist

- `authorization`: a resource can name a parent. Who may share the parent manages its children. `everyone` can be granted a right.
- `transactions`: `begin`, `commit` and `rollback` move out of `sql` into an interface of their own that needs no grant, because events, jobs and notifications belong to the transaction too.
- `identity`: the kind of actor `anonymous`.
- `sql`: full-text search of PostgreSQL is allowed in queries and migrations. The SDK offers statements with bound parameters besides its simple queries.
- `events`: the platform itself publishes `person.removed` and `group.removed`.
- Manifest: an import from another plugin can be optional. Without a provider the call answers `unavailable`.
- `log`, `types` and `transactions` need no grant and are not listed for approval.
