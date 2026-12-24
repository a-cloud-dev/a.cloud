# Interfaces of the services

Status: contract fixed for version 1.0.0. The built interfaces are in `crates/platform/wit`. These files replace the table in [services.md](../services.md) as soon as a service is built and move to `crates/platform/wit`.

## Rules for every interface

- All interfaces share `types.error`. `denied`, `not-found` and `unavailable` carry no text, so they tell a plugin nothing about other people's data. The five existing interfaces change to it in one step.
- Ids are opaque text, times are microseconds since 1970 in UTC, structured values are JSON text checked against a size limit.
- Lists are pages with `after` and `limit`, never everything.
- Nothing names the acting person, the plugin or the tenant. The platform knows them from the call; a plugin cannot claim them.
- Every function is allowed only with its grant and is checked against live rights on each call.
- Changes made inside a database transaction of the plugin (`events`, `jobs`, `notifications`, `search`, `live`) take effect when it commits and not at all when it is rolled back. A result that is too large and a statement that is given up on undo the whole transaction: until `rollback`, every statement and `commit` answer `conflict` and nothing is stored.
- `savepoint` marks a point in the transaction. `rollback-to-savepoint` undoes the statements and the work since the mark, also after a failed statement; `release-savepoint` keeps them, and undoes them with `conflict` when one had failed. Savepoints have no names, stack up to 16, and `commit` or `rollback` end all of them.
- `everyone` is a grantee like a person or a group: every enabled person holds what is shared with it. In `notifications.send` the recipient `everyone` means every enabled person who may see the subjects, up to 5,000; past that the call answers `limit`.

## Decisions

| Interface | Decision |
| --- | --- |
| `blobs` | A finished upload is valid for this call. `keep` makes it permanent and counts it, `release` gives it back. Ids of other plugins are `not-found`. A blob is 256 MiB at most, one call uploads 512 MiB at most and a plugin keeps 5 GiB at most per tenant; more is `limit` |
| `files` | A plugin sees only what a person chose in the file picker or gave it as a folder, for this plugin and tenant; a number nobody chose is `not-found`, like one that does not exist. Every call checks again: the choice still stands, the person who chose may still read it, and the person acting may too. So one choice widens nobody's rights: whoever has no right of their own on an attachment sees nothing, no name either, as with hidden files in Projects. A plugin therefore stores ids and asks on every view. Without a person (jobs, events) only reading inside given folders. Writing needs a choice with changes allowed, the giving person's right and the acting person's right. `open` gives a blob for this call that cannot be kept, up to 256 MiB, 64 per call. `create` takes a folder and never overwrites; `replace` with `keep.version` keeps the old version and nothing later overwrites the new content; with `keep.running` (autosave) it replaces the running version of the same person for 15 minutes, never the state from before that session or the work of somebody else; a changed `version`, a taken name or a lock is a `conflict`. Neither works inside a transaction |
| Given files and folders | The file picker of the platform says what the plugin gets and offers changes as a separate, unchecked box. The plugin can ask for the picker but never answer it, and an administrator cannot choose a file of somebody else. The person takes a choice back under Account, Files in apps, at once; giving and taking back are audited. A plugin that subscribes to `file.changed`, `file.removed` or `folder.withdrawn` of `platform` hears about what was chosen for it: the subject is the file (`file:{id}`) or, for a chosen folder that is gone, trashed, taken back or no longer readable by whoever gave it, `folder:{id}`. Inside a given folder every changed or new file is named; more than 500 at once become one `file.changed` of the folder. Changes waiting to be delivered are joined per file. Nothing runs on the write path: a sweep of the plugin work compares the stored version with the folder version (a lost right is noticed within a minute) |
| Thumbnails | A plugin does not make them. `page.files` with `thumbnail` uses those of the core, which are made in its sandbox and cached |
| `events` | Carry the name and what they are about, never content. The subscriber asks the owner, who checks the rights. Subscriptions stand in the manifest, not in code |
| `event-handler`, `job-handler` | An error text means try again later, with growing pauses, then it is shown to the administrator. Handlers can run twice and must cope with it |
| `jobs` | A `key` makes a job unique: the same key replaces the waiting one. Schedules stand in the manifest and call the same handler with empty input |
| `notifications` | `kind` points to texts in the manifest, one per language; `arguments` fill the gaps. The platform drops recipients who may not see `about` and returns how many remain |
| `search` | `about` decides who may find an entry. After an index is lost, the platform reads everything again through `search-source` |
| `live` | Says that something changed. Open pages load again with their own rights |
| `http-client` | Hosts stand in the grant, one approval per host of `capabilities.http`; https on port 443 only, names only, no addresses. Every name is resolved by the core and refused when any answer is private, loopback, link-local or reserved; the connected address and every redirect (at most 5) are checked again. A header can name a secret, filled in only for the host it was set for; on a redirect to another host secrets, `authorization` and `cookie` are dropped. The server at that host sees the secret and can answer with it. Not inside a transaction. 32 requests per call and 600 per minute, 30 s at most (10 s when `timeout-ms` is 0), a request body 32 MiB, an answer 64 MiB, above 256 KiB as a blob. `limit` for time, size and number, `denied` for a refused host or address, `unavailable` when the request fails |
| `secrets` | Can be set, used and removed, never read. `set` names the host the value may be sent to, one of `capabilities.http`; setting again replaces value and host together. Stored sealed per plugin and tenant; names are a-z 0-9 `_ - . :` up to 64, a value is one line up to 4096 bytes, 200 per plugin and tenant. `set` and `remove` belong to the transaction of the plugin. The keys a manifest names under `[secrets]` (name and label) can also be entered by an administrator under Admin, Apps, Keys: the value is written only, shown as set or not set, and bound to one of the hosts of `capabilities.http` chosen there |
| `directory` | Finds only people and groups the current person may see |
| `acloud:serve` | `method` is as sent. `path` is decoded and whole. Headers are those a WebDAV client needs, never credentials. Who asks is `identity`, as in every call |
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
| `acloud:media` | Rooms for voice, video and data without Matrix |

- A port writes through the same code as the protocol. ETag, sync token, UID and scheduling stay the task of the native side, the core or a [server service](../core-boundary.md), and a phone sees the change like any other.
- All functions act for the current person with that person's rights.
- Events of encrypted rooms arrive without content. Keys never reach a plugin, and their text reaches neither search nor notifications.
- A page opens a call with the element `CallRoom room="…"`; the cloud asks for camera and microphone, joins and announces it. The plugin sees no ticket, address, key or media, only who is there. The policy that allows the media server applies to the pages of apps approved for `calls`; walking elsewhere with a call running keeps that document.
- A blob of a port is a reference. Nothing is copied until somebody reads it, so a page can name many pictures at no cost.
- Reading all mail together with `submission.send` can carry mail out of the organisation. The approval names both as one risk. `send` works only for a signed in person and is limited.
- The core publishes events and `live` changes with subjects of its own, such as `matrix.room`, `mail.mailbox` and `dav.collection`. An app may use them in `about` and `watch`; the core checks the right to them. The manifest says how the app opens a search hit or a notification of such a subject.

## Additions to interfaces that exist

- `authorization`: a resource can name a parent. Who may share the parent manages its children. `everyone` can be granted a right.
- `transactions`: `begin`, `commit` and `rollback` move out of `sql` into an interface of their own that needs no grant, because events, jobs and notifications belong to the transaction too.
- `identity`: the kind of actor `anonymous`.
- `search`: `find` searches the plugin's own entries for the person in the call, by word and by the start of a title, and returns only what that person may see. There is no full-text search of PostgreSQL in `sql`.
- `events`: the platform itself publishes `person.removed` and `group.removed`.
- Manifest: an import from another plugin can be optional. Without a provider the call answers `unavailable`.
- `log`, `types` and `transactions` need no grant and are not listed for approval.

## Mail

Built: `mail`, `mail-submission` and `mail-delivery` in `crates/platform/wit`. They replace the draft `ports/mail.wit`.

- All three act only for the signed in person. A call without a person is `denied`.
- A plugin never gets the HTML of a message. `messages` has the text, `display` the message as blocks that the core parsed and cleaned (paragraphs, lists, tables, pictures, links to `http`, `https` and `mailto` only), at most 512,000 characters and 20,000 pieces. `source` stays the raw message.
- The element `MailBody` of the core shows one message by its id. It loads the blocks itself, so nothing of the body passes through the plugin, and it needs the person's approval of the plugin to read mail. Pictures from the web stay off until the person allows them for the message or the sender; then the core fetches them: `https` only, public addresses at every lookup and redirect, no cookies or referrer, PNG, JPEG, GIF or WebP, 8 MiB, 15 seconds. "Always for this sender" does not apply to junk, and a sender address can be forged.
- A draft takes `document`, the value of the rich text element. The core writes the HTML and the text version from it. `quotes` names a message to quote below; its HTML is cleaned first.
- Bodies are at most 200 KiB each and 600 KiB per call, `is-truncated` says so. Attachments and the whole message are read as blobs.
- `send` stores a draft and waits at least `undo-seconds` (at most 120) or until `send-at` (at most a year). `cancel` leaves the draft. The core sends within two seconds after the time, files the message as sent and removes the draft. The same `key` answers with the first submission. A send that is cut off and repeated finds its queue entry, its local delivery and its sent copy again.
- `changes-since` without a token gives the token to start from. The platform event `mail.changed` has the subject `person` and the id of the person, and many changes before a delivery are one event.
- `mark`, `move-to` and `remove` take whole threads or single messages and are safe to repeat. `remove` moves to the trash and deletes only what is in it.
- Labels are IMAP keywords: lower case, without spaces.

## Chat

Built: `chat` in `crates/platform/wit`. It replaces the draft `ports/matrix.wit`.

- Only the signed in person. Reading checks membership and history visibility in the query, writing goes through the event rules, power levels, size and rate limits of the Matrix server, as for any Matrix client. Plugin writes use the virtual device `PORT`.
- A plugin has no keys. Encrypted events have `is-encrypted` and no `content`, and `send` and `edit` in an encrypted room are a `conflict`. A room a plugin creates is not encrypted unless the server requires it.
- `read` without a `thread` is the main timeline: messages and room changes, without thread answers, edits and reactions. Those are folded into their event (`content` is the newest edit, `replies`, `reactions`).
- `content` is the Matrix event content as JSON. `formatted_body` in it is untrusted HTML: show `body`.
- `find` looks at the newest 20000 events first and searches everything only when that does not fill the page. `send` takes up to 20 messages, each with a `key`; the same key in the same room answers with the first event. `create` has a key too, and a direct chat that exists is returned instead of a second one.
- Files: a message with `file` content takes a blob as large as any upload (256 MiB), `open-media` returns a blob for the `mxc` address of an event the person can see.
- The platform event `chat.changed` has the subject `person` and is coalesced; it covers events, memberships and read markers. `changes-since` then names the rooms. Typing is kept in memory only and raises no event: `who-types` and `open` read it.
- Missing: presence (the server has none), thumbnails, sharing a file of Files into a room, spaces, pinned messages, link previews, forwarding.

## Calls

Built: `calls` in `crates/platform/wit`, for calls in Matrix rooms. A call of this port and a call of a Matrix client are the same LiveKit room. `acloud:media` (rooms without Matrix) is not built.

- `active` names who is in the calls of rooms the person joined, from the `org.matrix.msc3401.call.member` state. Changes raise `chat.changed`.
- `join` returns a ticket: one use, 60 seconds, only for the signed in person. `POST /calls` with `{ticket}` answers with the LiveKit address, the token and the room, announces the membership and writes the audit entry. The plugin sees none of it.
- `leave` ends the memberships this way of joining announced, not those of other Matrix clients.
- Rooms with encryption are refused: their media would need the keys of the person's devices.

Missing until a plugin page can hold a call. Plugin code runs in a worker inside a sandboxed frame without network, and that frame's `permissions-policy` forbids camera and microphone, so a plugin cannot and must not open a call itself.

1. A component `CallRoom` in the remote interface catalogue, drawn by the shell in its own document: it takes the ticket, calls `POST /calls`, connects with `livekit-client` and calls `leave` when it closes.
2. The document that holds that component needs `camera=(self), microphone=(self), display-capture=(self)` and the LiveKit address in `connect-src`. `server/src/http/middleware/page_media.rs` does this for pages that ask for it. The shell is one document across visits, so either the app pages of a plugin with this grant are opened by a full page load, or every page of a person who has such a plugin carries the policy.
3. The frame of the plugin itself stays as it is. It needs neither the permissions nor `allow=` attributes, also with the sealed surfaces.
4. Ringing: a push for an incoming call. Today only the event `chat.changed` and the notifications of messages exist.

## Calendars and address books

Built: `collections` and `scheduling` in `crates/platform/wit`, both in `acloud:platform`. The core stays the only store; CalDAV and CardDAV work with or without a plugin.

- Both act for the signed-in person only. A job or an event handler gets `denied`.
- A write names the `etag` it saw. A `put` without one means the object must not exist. Whoever wrote in between, a phone or another page, causes `conflict`; nothing is overwritten. One `apply` is one transaction of at most 200 operations. It does not belong to a `sql` transaction of the plugin.
- Invitations are sent by the core, the same way as for a sync client. `respond` answers the whole series.
- `addresses` gives the form in which `ORGANIZER` and `ATTENDEE` name people of the directory, `my-addresses` every form that stands for the caller. The user name is in it, so it is asked here and not part of the directory.
- Private events of others are missing and confidential or busy-only ones say `Busy`, everywhere. Lists by name, text and label hold only public objects of others.
- `entries` is sorted by name and filtered by text or label; load the rows shown with `get`. A page holds at most 512 KiB of data; an object above 900 KiB comes with empty `data`.
- `collection.changed` of source `platform` tells a subscriber that a collection or its shares changed, whoever wrote. It carries the subject `calendar` or `address-book` with its id and is coalesced while it waits. The handler calls `live.changed` so that open pages load again.
- `between` takes at most 14 months and reports an object with 1000 occurrences or more in `truncated`.

Limits of this version:

- A calendar subscribed to a feed lives in the tables of the Calendar plugin. It is shown beside the calendars and does not sync to phones.
- There is no undo in the port. A plugin writes the earlier data again with the new `etag`.

### Reminders

A plugin that exports `acloud:platform/alarm-handler` and subscribes to `platform/collection.alarm` is told when an alarm of a calendar event is due. One without the other is refused when it is installed. The administrator approves it as "Receives the reminders of all people".

- Told are the owner of the calendar and the people who may change it; an event marked private only the owner. Each is told once per occurrence and alarm, also with two servers and after a restart.
- The right is checked again when the alarm is handed over. A person who is disabled or lost the share gets nothing, also when the alarm was already waiting.
- An alarm missed while the server stood still is delivered up to one hour late, later it is dropped.
- The core keeps the next alarm of each event and looks only at those that are due, every 30 seconds.
- Read are alarms relative to the start or end, up to 28 days, as the first event of a series has them. Alarms with a fixed date and alarms of changed single occurrences are not. All-day events count from midnight UTC.

