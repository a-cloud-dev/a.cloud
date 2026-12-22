# What belongs in the core

There are three layers.

| Layer | What it holds | How it runs |
| --- | --- | --- |
| Core | Accounts, rights, files, plugin engine, store, shared services, user interface | The a.cloud server |
| Server services | Protocol servers that are no app and no file storage: the mail server and the Matrix server with call signalling | Native programs of their own, each can be left out |
| Plugins | Every app | Sandboxed components, one short call at a time |

The core does not know what a mail or a chat room is. A protocol server is not a plugin either: it keeps connections open and works while nobody is signed in, and a plugin lives for one call.

The core holds only what every plugin needs or what must not be left to a plugin. Everything a user would call an app is a plugin, also when a.cloud publishes it. Official plugins use the same packages, grants and interfaces as any other.

## Stays

| Part | Why |
| --- | --- |
| Users, groups, sessions, sign-in, SSO, passkeys, tokens | Identity must not depend on a plugin |
| Roles, grants, network zones, audit, security overview | Every hop is checked against them |
| Plugin engine, registry, activation, broker, MCP gateway | Runs the plugins |
| Files, versions, shares, locks, WebDAV and the Nextcloud sync protocol | One storage and one access check for all apps, reached through `acloud:platform/files` and `blobs` |
| Events, jobs, notifications, search index, settings, backup, health | General services; an app only feeds them |
| App shell, navigation, the component library `ui`, theme, icons, language, accessibility rules | One look for every app |
| Administration | Operators need it when a plugin is broken |

## Protocols and their data

Phones and desktop programs sync with a protocol server, not with an app. What such a client syncs is the state of the protocol: a calendar object with its ETag and sync token, a mailbox with UID and MODSEQ, a room with its events. This state and its rules stay native, next to the server of the protocol. Apps read and change it through ports.

| Protocol | Native side | Plugin |
| --- | --- | --- |
| WebDAV, CalDAV, CardDAV | In the core, because they share storage and rights with files. Requests, collections, objects, sync tokens, sharing of collections, scheduling between accounts | Calendar and Contacts: pages, views, feeds, reminders, import and export |
| IMAP, SMTP | Mail service. Connections, mailboxes, delivery, submission, rules that run at delivery, domains and keys | Mail: pages, reading, writing, settings of rules |
| Matrix, call signalling | Matrix service. The whole Matrix server with rooms and events, media tokens | Chat and Calls: pages, bell texts, meetings, guest lobby |
| Office, PDF, TeX | Sandboxed child processes | Editors and document workflows |

- No plugin is on the path of a protocol request. A client syncs as fast as today, and it keeps syncing while an app is off, being updated or not installed.
- The store is the truth. A plugin writes through the port first and then its own tables. It learns of changes from durable events and repairs what it missed.
- Switching an app off removes its pages. Each protocol has its own switch for administrators.
- The native side feeds protocol data to search itself. The app only says how a hit is opened. Without the app the hit is not shown.
- A port carries protocol terms such as object, version or message, never the terms of one app. It is built with its first user and is stable only after the second.
- Large content crosses as a reference to a blob, never inline.

An earlier version of this page gave the data to the plugins. That would have put a sandboxed call into every sync request, tied clients to the state of an app, and split transactions that must not be split, such as assigning a UID or appending a Matrix event.

### Rules for server services

- A service is a program of its own with its own code, tables and database role. It sees no tables of the core, and the core sees none of the service. The rule "SQL only in `crates/core`" becomes "SQL only in the store module of the core or of a service".
- It answers a port such as `acloud:mail`. A plugin cannot tell who answers. Another program, for example a different mail server, can take its place through an adapter.
- It asks the core for sign-in, rights, blobs, events and search through one narrow internal interface with a credential of its own. It never gets the rights of the core.
- The broker checks grant and person before a call reaches the service. The service checks the person's right to its own data once more.
- The mail service takes input from strangers. It runs without access to files, secrets and tables of the rest, so that a fault there does not reach them.
- Without the service its port answers `unavailable`, and everything else works.
- Transactions do not span core and service. A plugin writes through the port first and repairs from events.

The mail server and the Matrix server leave the core together with the apps Mail and Chat. Until then they stay where they are, and the ports hide the difference. Whether calendar and contacts sync follow is decided after that, with measurements.

## Leaves

| App | Today |
| --- | --- |
| Projects, Wiki | Source already in the plugins repository, still compiled into the core |
| Calendar, Contacts | `crates/core`, `server` |
| Chat, Calls and Meet | `server`, `server/resources`, `crates/core/src/calls` |
| Mail | `crates/mail/src/web`, `server`, `server/resources` |
| Drive interface, home page widgets, AI panel | `server`, `server/resources` |
| Editors for documents, sheets, slides, PDF and TeX | `crates/editor`, `server`, `server/resources` |

## Rules

- The core has no domain of a server service: no mail, no rooms.
- The core and the server name no app: no app tables in core migrations, no app routes, no app types in `crates/api`, no app texts or pages in the shell. Until the services have left, protocol names such as `imap` and `matrix` are on the same shrinking list as the apps; `dav` stays.
- An app brings its own tables, WIT, HTTP handlers, pages, texts, search entries, notifications and MCP tools.
- Pages of an app use the `ui` library and theme of the core. An app ships no own controls and no own style.
- A plugin that needs something only the core has gets a general interface under `acloud:platform`, never an interface named after the app.
- An app is moved in one step: the plugin works, then the native code, tables, routes and tests in the core are deleted in the same merge. There is no period with two versions.
- A `cargo xtask verify` check refuses app names in the core. Apps that have not moved yet are on a list that may only get shorter.

## Order

Projects, Wiki, Contacts, Calendar, Chat with Calls and the Matrix service, Mail with the mail service, Drive interface with home and AI panel, the editors.

The TeX editor is missing until it is ported; the server compile and the TeX project APIs stay.
