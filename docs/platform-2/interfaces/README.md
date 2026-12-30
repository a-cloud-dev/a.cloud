# Interfaces and their rules

The contracts are WIT files:

| Package | Where |
| --- | --- |
| `acloud:platform` | `crates/platform/wit` |
| `acloud:http`, `acloud:serve` | `crates/api/wit` |
| `acloud:service` | `crates/runtime/wit` |
| `acloud:page`, `acloud:shell` | `page.wit` and `shell.wit` in this folder |

This page says how they behave. [capabilities](../capabilities.md) says what each one is for.

## Rules for every interface

- All interfaces share `types.error`. `denied`, `not-found` and `unavailable` carry no text, so they tell a plugin nothing about other people's data.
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
| `files` | A plugin sees only what a person chose in the file picker or gave it as a folder, for this plugin and tenant; a number nobody chose is `not-found`, like one that does not exist. Every call checks again: the choice still stands, the person who chose may still read it, and the person acting may too. So one choice widens nobody's rights: whoever has no right of their own on an attachment sees nothing, no name either, as with hidden files in Projects. A plugin therefore stores ids and asks on every view. Without a person (jobs, events) only reading inside given folders. Writing needs a choice with changes allowed, the giving person's right and the acting person's right. `open` gives a blob for this call that cannot be kept, up to 256 MiB, 64 per call. `create` takes a folder and never overwrites; `replace` with `keep.version` keeps the old version and nothing later overwrites the new content; with `keep.running` (autosave) it replaces the running version of the same person for 15 minutes, never the state from before that session or the work of somebody else; `replace-end` sends only what changed at the end: the first `kept` bytes of `expected-version` stay and `end` follows them. It has the conditions of `replace`, counts the whole new file against the quota and 256 MiB, and a `kept` beyond the file is `invalid`. A person has one such file put together at a time: the next one waits its turn for up to ten seconds, then it is a `limit`. At most 10 GiB of them an hour, counted over all servers and apps; beyond that it is a `limit` that says when it goes on. After either `limit` try again later, the whole file is no way around it; a changed `version`, a taken name or a lock is a `conflict`. Neither works inside a transaction |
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
| `directory` | Finds only people and groups the current person may see. `positions` gives job titles and departments with the same right as names, at most 200 people; an app acting for itself gets them only for members of groups that something of the app is shared with. It is a function of its own, because a field more in `party` would stop every app that was published before |
| `profiles` | Changes job title and department of a person. It needs a right of its own that an administrator allows, and even then every call is `denied` unless an administrator of the cloud is signed in and did it in this very app: the request changes something and follows a click or Enter on its page by at most 5 seconds. The shell of the browser sees the press, not the code of the app, and says so to the server in the header `X-Plugin-By-Hand`, once for each press; an app cannot set headers. One request may change many people. Never for the app itself, a guest, a request a page sends by itself, the api of an app under `/plugins`, a job, an event, a tool for assistants or a call from another app. Not inside a transaction. `allowed` says what may be changed; what single sign-on delivers is `invalid`. A network rule on the administration counts here too. The audit log names the app, the person and the address (`person.position`). What stays: an app with this right can use a press that looked like something else, so it goes only to apps you trust |
| `acloud:serve` | `method` is as sent. `path` is decoded and whole. Headers are those a WebDAV client needs, never credentials. Who asks is `identity`, as in every call |
| `acloud:page` | `input` and `props` are JSON. `only` names the props an Inertia partial reload asks for. The platform makes the Inertia answer, a plugin never writes its headers. `invalid` names fields with their message, the field `""` is the form as a whole. `done` answers without loading anything again, `data` returns a value to the caller |
| Files on a page | `visit.files` are finished uploads; the bytes never pass through the plugin. A component names a file by its `key` in `page.files`; the platform serves it to this viewer only, with safe headers and for a limited time A file of the page is either a blob of the plugin or a Drive entry (`source.file`). The Drive entry is shown in its newest content; every request checks the choice, the viewer's own right and that the plugin still holds `files`, supports ranges and sends the same headers as a blob, `thumbnail` with the core thumbnail. Nothing is copied into the plugin's storage |
| `watch` | The platform checks the right to `about` once more and loads only the props in `only` again. Changes in quick succession become one reload |
| `about` in `search` and `notifications` | A list. The reader must be allowed to see every subject in it, otherwise titles of restricted pages would leak. An empty list is `invalid` |
| `farewells` | Free, but only while the app answers `person.removed`, named by the id of the event, and only for the things of that person. `leave-later` is for the background work of the app, `new-owner` and `settled` for its answer to `thing.handed-over` and `thing.deleted`. See [access](../access.md) |
| `package-files` | Free, reads only. The files of the one folder a manifest names with `package_files`: that name is a plain folder beside the component, none of `assets`, `migrations`, `page` and `tools`. At most 1500 files, a file up to 32 MiB, together with the assets 128 MiB. An app sees the files of the version that is running and no others; a path is looked up in the list of the package and is never a path on the server. `read` names the `edition` that `get` or `list` returned: when an update changed the file in between, it is a `conflict` and the app opens the file again, so two versions never mix |
| `identity.standing-of` | For the app itself in jobs and events, never for a person; at most 100 ids. An id nobody knows is `unknown`, never `gone` |
| `directory.lookup` | Names for ids that are already known, at most 200. Unknown and invisible ones are missing in the answer |
| `acloud:shell` | Optional exports: a number for the navigation and entries for the home page. The platform asks all plugins at once with a short time limit. Links such as entries of the New menu or for a person stand in the manifest |

## Ports to protocols

A port is stable only after its second user.

- A port writes through the same code as the protocol. ETag, sync token, UID and scheduling stay the task of the native side, the core or a [server service](../core-boundary.md), and a phone sees the change like any other.
- All functions act for the current person with that person's rights.
- A blob of a port is a reference. Nothing is copied until somebody reads it, so a page can name many pictures at no cost.
- `mail-submission.send` can carry data out of the organisation. It works only for a signed in person and is limited.
- The core publishes events and `live` changes with subjects of its own, such as `dav.collection`. An app may use them in `about` and `watch`; the core checks the right to them. The manifest says how the app opens a search hit or a notification of such a subject.

## More rules

- `authorization`: `everyone` can be granted a right.
- `transactions`: an interface of its own that needs no grant, because events, jobs and notifications belong to the transaction too.
- `search`: `find` searches the plugin's own entries for the person in the call, by word and by the start of a title, and returns only what that person may see. `newest` goes through all of them page by page, the last changed first, up to 100 at a time. `next` is sealed and good only for the same search of the same person. A call looks at a fixed number of entries and then answers, so a page can be short or empty and still have a `next`; nothing says how many hits a person may not see. An entry that is put again while somebody turns the pages moves to the front and does not come twice. In both, `-word` leaves out what has the word in its title or text, and `"two words"` have to stand side by side. `sift` tells of up to 100 entries by their ids which match a query and which do not; an id in neither list is not known (no such entry, a change that is not taken in yet, or an entry the person may not see), so an app that leaves things out by a word acts only on `not-matching`. There is no full-text search of PostgreSQL in `sql`.
- `events`: the platform itself publishes `person.removed` and `group.removed`, and `group.changed` when someone joins or leaves a group or is switched off or on. Several changes that wait together arrive once.
- Manifest: an import from another plugin can be optional. Without a provider the call answers `unavailable`.
- `log`, `types`, `transactions` and `peers` need no grant and are not listed for approval.
- `peers`: `is-installed` says whether another plugin runs in the same generation and is switched on, for plugins the manifest names under `[peers]` only. Any other name is `invalid`, whether or not it exists.

## Sending mail

`mail-submission` sends through the one mail server that the administrator enters under Outgoing mail. The cloud has no mailboxes and receives nothing.

- Only the signed in person. A call without a person is `denied`.
- Every message comes from the sender address of the server, with the name of the person. Answers go to the confirmed address of the person. `identities` is empty and `send` is `unavailable` while no server is set up; without a confirmed address there is no identity either.
- A draft takes `document`, the value of the rich text element. The core writes the HTML and the text version from it. Attachments are blobs, for example a calendar invitation with its own media type.
- `send` waits at least `undo-seconds` (at most 120) or until `send-at` (at most a year), and `cancel` works until then. The same `key` answers with the first submission.
- A recipient the server refuses for now is tried again up to six times. `submissions` tells the state per recipient.
- At most 100 messages and 500 recipients per person and hour, 100 people and 20 attachments with 20 MiB per message.

## People by account name and address

`directory.accounts` names the accounts of up to 200 ids, `directory.by-address` finds people by confirmed address or account name. Both answer in the order asked. An unknown person and one the asking person may not see get the same empty answer. A confirmed address wins over an account name that looks like it.

## The time zones of people

`directory.time-zones` gives the zones up to 200 people keep, in the order asked. It is empty for somebody who keeps none, for an unknown id and for somebody the one who asks may not see, and nothing tells the three apart. A signed-in person gets the zones of everybody `lookup` names. A service gets only those of people who own something of its own plugin in its tenant or were given something of it, alone, through a group or as everyone. Nothing is cached.

## The people in a group

`directory.members` gives them in the order of their ids, up to 200 after a given person, as `find` shows people: nobody who is switched off and no team. A signed-in person reads the groups they are in themselves, an administrator reads all. Everybody else gets `denied`, with the same answer for a group that does not exist, although `find` shows the names of all groups. Only an administrator is told `not-found`. A service has no person: it reads only groups that hold a share on something of its own plugin in its tenant, and gets `denied` for every other, whether it exists or not. What a service reads serves to tell people something and is not shown to others. Nothing is cached, so who left is missing in the next answer. An app that keeps the people itself listens to `group.changed`.
