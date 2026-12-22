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
| `files` | With a person: always that person's rights. Without one (jobs, events): only reading, and only inside folders a person has given to the plugin (`granted`). Both are checked on every call: the grant, and that the person may still read the folder. `create` and `replace` take the id of a blob. A changed `version` is a `conflict` |
| Given folders | A person picks a folder in a dialog of the platform and sees what the plugin may do with it: read it at any time, also in the background. They take it back in the same place, at once. The plugin can ask for the dialog but never answer it, and an administrator cannot give a folder of somebody else. The plugin then gets `file.changed` and `file.removed` from source `platform` for files in there, with the subject `file` and its id. When a grant ends it gets `folder.withdrawn` and removes what it derived from the files |
| Thumbnails | A plugin does not make them. `page.files` with `thumbnail` uses those of the core, which are made in its sandbox and cached |
| `events` | Carry the name and what they are about, never content. The subscriber asks the owner, who checks the rights. Subscriptions stand in the manifest, not in code |
| `event-handler`, `job-handler` | An error text means try again later, with growing pauses, then it is shown to the administrator. Handlers can run twice and must cope with it |
| `jobs` | A `key` makes a job unique: the same key replaces the waiting one. Schedules stand in the manifest and call the same handler with empty input |
| `notifications` | `kind` points to texts in the manifest, one per language; `arguments` fill the gaps. The platform drops recipients who may not see `about` and returns how many remain |
| `search` | `about` decides who may find an entry. After an index is lost, the platform reads everything again through `search-source` |
| `live` | Says that something changed. Open pages load again with their own rights |
| `http-client` | Hosts stand in the grant. A header can name a secret, its value never reaches the plugin. Large answers arrive as a blob |
| `secrets` | Can be set, used and removed, never read |
| `directory` | Finds only people and groups the current person may see |
| `acloud:page` | `input` and `props` are JSON. `only` names the props an Inertia partial reload asks for. The platform makes the Inertia answer, a plugin never writes its headers. `invalid` names fields with their message, the field `""` is the form as a whole. `done` answers without loading anything again, `data` returns a value to the caller |
| Files on a page | `visit.files` are finished uploads; the bytes never pass through the plugin. A component names a file by its `key` in `page.files`; the platform serves it to this viewer only, with safe headers and for a limited time |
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
| `acloud:matrix` | Rooms, events, media, calls in a room |
| `acloud:media` | Rooms for voice, video and data without Matrix |

- A port writes through the same code as the protocol. ETag, sync token, UID and scheduling stay the task of the native side, the core or a [server service](../core-boundary.md), and a phone sees the change like any other.
- All functions act for the current person with that person's rights. Two exceptions, each a grant of its own: `alarms.due` reads the alarms of everybody, `managed-collections` writes collections that belong to the plugin and that people can only read.
- With the role `busy` the core hides title and details before the plugin sees them.
- Events of encrypted rooms arrive without content. Keys never reach a plugin, and their text reaches neither search nor notifications.
- `join` and `join-call` return a ticket only the component `CallRoom` can redeem. The plugin sees no address, key or media.
- A blob of a port is a reference. Nothing is copied until somebody reads it, so a page can name many pictures at no cost.
- Reading all mail together with `submission.send` can carry mail out of the organisation. The approval names both as one risk. `send` works only for a signed in person and is limited.
- The core publishes events and `live` changes with subjects of its own, such as `matrix.room`, `mail.mailbox` and `dav.collection`. An app may use them in `about` and `watch`; the core checks the right to them. The manifest says how the app opens a search hit or a notification of such a subject.

## Additions to interfaces that exist

- `authorization`: a resource can name a parent. Who may share the parent manages its children. `everyone` can be granted a right.
- `transactions`: `begin`, `commit` and `rollback` move out of `sql` into an interface of their own that needs no grant, because events, jobs and notifications belong to the transaction too.
- `identity`: the kind of actor `anonymous`.
- `sql`: full-text search of PostgreSQL is allowed in queries and migrations. The SDK offers statements with bound parameters besides its simple queries.
- `events`: the platform itself publishes `person.removed` and `group.removed`.
- Manifest: an import from another plugin can be optional. Without a provider the call answers `unavailable`.
- `log`, `types` and `transactions` need no grant and are not listed for approval.

## Mail

Built: `mail`, `mail-submission` and `mail-delivery` in `crates/platform/wit`. They replace the draft `ports/mail.wit`.

- All three act only for the signed in person. A call without a person is `denied`.
- `message.html` is the untrusted source of the sender. No component draws HTML, so a plugin shows `text`, which the core derives from the HTML when a message has no text version. It must never put `html` into anything that interprets it. Showing formatted mail needs a component of the core that sanitizes and draws it in a sealed frame; it does not exist yet, and with it remote pictures with consent.
- Bodies are at most 200 KiB each and 600 KiB per call, `is-truncated` says so. Attachments and the whole message are read as blobs.
- `send` stores a draft and waits at least `undo-seconds` (at most 120) or until `send-at` (at most a year). `cancel` leaves the draft. The core sends within two seconds after the time, files the message as sent and removes the draft. The same `key` answers with the first submission.
- `changes-since` without a token gives the token to start from. The platform event `mail.changed` has the subject `person` and the id of the person, and many changes before a delivery are one event.
- `mark`, `move-to` and `remove` take whole threads or single messages and are safe to repeat. `remove` moves to the trash and deletes only what is in it.
- Labels are IMAP keywords: lower case, without spaces.
