# What belongs in the core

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

## Ports and protocols stay for now

The core offers ports, plugins hold the business logic. A port is a general interface under `acloud:platform`. A protocol server that needs a socket, a long connection or a strict standard stays native in the core and speaks to plugins through a port.

| Protocol | Stays in the core | Belongs to the plugin |
| --- | --- | --- |
| WebDAV, CalDAV, CardDAV | Requests, locks, sync tokens, sign-in of clients | What a calendar or contact is, its rules and its data |
| IMAP, SMTP | Connections, parsing, delivery, TLS | Mailboxes, folders, rules, search, interface |
| Matrix, calls signalling | Federation and media connections | Rooms, messages, moderation, interface |
| Office, PDF and TeX engines | Sandboxed child processes | Editors and document workflows |

A port carries protocol terms such as resource, version, message or bytes, never the terms of one app. Whether a protocol later moves into a plugin package is decided after the apps have moved, with measurements.

## Leaves

| App | Today |
| --- | --- |
| Projects, Wiki | Source already in the plugins repository, still compiled into the core |
| Calendar, Contacts | `crates/core`, `server` |
| Chat, Calls and Meet | `crates/core`, `server` |
| Mail | `crates/core`, `server` |
| Drive interface, home page widgets, AI panel | `server`, `server/resources` |
| Editors for documents, sheets, slides, PDF and TeX | `crates/editor`, `server`, `server/resources` |

## Rules

- The core and the server name no app: no app tables in core migrations, no app routes, no app types in `crates/api`, no app texts or pages in the shell.
- An app brings its own tables, WIT, HTTP handlers, pages, texts, search entries, notifications and MCP tools.
- Pages of an app use the `ui` library and theme of the core. An app ships no own controls and no own style.
- A plugin that needs something only the core has gets a general interface under `acloud:platform`, never an interface named after the app.
- An app is moved in one step: the plugin works, then the native code, tables, routes and tests in the core are deleted in the same merge. There is no period with two versions.
- A `cargo xtask verify` check refuses app names in the core. Apps that have not moved yet are on a list that may only get shorter.

## Order

Projects, Wiki, Contacts, Calendar, Chat with Calls, Mail, Drive interface with home and AI panel, the editors.
