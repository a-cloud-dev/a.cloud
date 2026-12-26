# What belongs in the core

There are three layers.

| Layer | What it holds | How it runs |
| --- | --- | --- |
| Core | Accounts, rights, files, plugin engine, store, shared services, user interface | The a.cloud server |
| Server services | Protocol servers that are no app and no file storage. None exists today | Native programs of their own, each can be left out |
| Plugins | Every app | Sandboxed components, one short call at a time |

The core does not know what a mail is. A protocol server is not a plugin either: it keeps connections open and works while nobody is signed in, and a plugin lives for one call.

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

Phones and desktop programs sync with a protocol server, not with an app. What such a client syncs is the state of the protocol: a file with its ETag and sync token. For files this state and its rules stay native, next to the server of the protocol. Every other protocol belongs to the plugin that owns its data.

| Protocol | Native side | Plugin |
| --- | --- | --- |
| WebDAV | In the core, because it shares storage and rights with files. Requests, locks, sync tokens | Files: pages and views |
| Office, PDF | Sandboxed child processes | Editors and document workflows |

- No plugin is on the path of a WebDAV, mail or Matrix request; calendars and address books are the exception, their plugins answer them. A client syncs as fast as today, and it keeps syncing while an app is off, being updated or not installed.
- The store is the truth. A plugin writes through the port first and then its own tables. It learns of changes from durable events and repairs what it missed.
- Switching an app off removes its pages. Each protocol has its own switch for administrators.
- The native side feeds protocol data to search itself. The app only says how a hit is opened. Without the app the hit is not shown.
- A port carries protocol terms such as object, version or message, never the terms of one app. It is built with its first user and is stable only after the second.
- Large content crosses as a reference to a blob, never inline.

An earlier version of this page gave the data to the plugins. That would have put a sandboxed call into every sync request, tied clients to the state of an app, and split transactions that must not be split, such as assigning a UID.

### Rules for server services

- A service is a program of its own with its own code, tables and database role. It sees no tables of the core, and the core sees none of the service. The rule "SQL only in `crates/core`" becomes "SQL only in the store module of the core or of a service".
- It answers an interface of its own. A plugin cannot tell who answers. Another program can take its place through an adapter.
- It is a provider: an extension with an interface of its own, described in its manifest. It reaches the core only through the platform interfaces granted to it. See [service interface](service-interface.md).
- The broker checks grant and person before a call reaches the service. The service checks the person's right to its own data once more.
- A service that takes input from strangers runs without access to files, secrets and tables of the rest, so that a fault there does not reach them.
- Without the service its port answers `unavailable`, and everything else works.
- Transactions do not span core and service. A plugin writes through the port first and repairs from events.

The calendar and the contacts have left: their plugins keep the data and answer CalDAV and CardDAV themselves. Mail has left: receiving, mailboxes, IMAP, rules, domains and keys belong to the Mail app. What stays is one outgoing mail server that the administrator enters, and one function to send a message through it, the same for every plugin. Chat and calls have left, too: their plugin keeps rooms and messages, serves its own clients and talks to a media server the administrator enters.

## Leaves

| App | Today |
| --- | --- |
| Projects, Wiki, Calendar, Contacts, Chat, Meet, Mail | Built-in pages and their code are removed; the protocol servers and their data stay. The apps come back as plugins |
| Drive interface, home page widgets, AI panel | `server`, `server/resources` |
| Editors for documents, sheets, slides, PDF | `crates/editor`, `server`, `server/resources` |

## Rules

- The core has no domain of a server service: no mailboxes, no rooms.
- The core and the server name no app: no app tables in core migrations, no app routes, no app types in `crates/api`, no app texts or pages in the shell. `dav` stays.
- An app brings its own tables, WIT, HTTP handlers, pages, texts, search entries, notifications and MCP tools.
- Pages of an app use the `ui` library and theme of the core. An app ships no own controls and no own style.
- A plugin that needs something only the core has gets a general interface under `acloud:platform`, never an interface named after the app.
- An app is moved in one step: the plugin works, then the native code, tables, routes and tests in the core are deleted in the same merge. There is no period with two versions.
- A `cargo xtask verify` check refuses app names in the core. Apps that have not moved yet are on a list that may only get shorter.

## Order

The plugins for Projects, Wiki, Contacts, Calendar, Chat with Calls and Mail, then the Drive interface with home and AI panel, then the editors.
