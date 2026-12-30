# What belongs in the core

There are two layers.

| Layer | What it holds | How it runs |
| --- | --- | --- |
| Core | Accounts, rights, files, plugin engine, store, shared services, user interface | The a.cloud server |
| Plugins | Every app, also the protocol servers of mail, calendars and contacts | Sandboxed components: short calls, and one [permanent part](service-interface.md) for ports and work without a visitor |

The core does not know what a mail is.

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

What a phone or a desktop program syncs is the state of a protocol, such as a file with its ETag and sync token. For files this state and its rules stay native, because WebDAV shares storage and rights with files. Every other protocol belongs to the plugin that owns its data.

| Protocol | Who answers |
| --- | --- |
| WebDAV and the Nextcloud sync protocol | The core (`crates/nextcloud`): requests, locks, sync tokens. No plugin is on the path of a file request. Administrators close all of it with one switch |
| CalDAV, CardDAV | The plugins Calendar and Contacts, on [paths of the server](capabilities.md#paths-of-the-server) approved for them |
| SMTP, IMAP | The plugin Mail, on ports of its own: receiving, mailboxes, rules, domains and keys |
| Chat and calls | The plugin Chat keeps rooms and messages, serves its own clients and talks to a media server the administrator enters |

Previews and the text of documents are made in sandboxed child processes (`crates/render`, `crates/extract`); editors and document workflows belong to plugins.

- The core only keeps one outgoing mail server that the administrator enters, and one function to send a message through it, the same for every plugin.
- An app that is switched off no longer answers its pages, paths and ports.
- Large content crosses as a reference to a blob, never inline.

## Rules

- The core has no domain of an app: no mailboxes, no chat rooms.
- The core and the server name no app: no app tables in core migrations, no app routes, no app types in `crates/api`, no app texts or pages in the shell.
- An app brings its own tables, WIT, HTTP handlers, pages, texts, search entries, notifications and MCP tools.
- Pages of an app use the `ui` library and theme of the core. An app ships no own controls and no own style.
- A plugin that needs something only the core has gets a general interface under `acloud:platform`, never an interface named after the app.
- `cargo xtask verify` (`app-logic`) refuses files in the core that carry the name of a field such as mail or chat and are not listed with a reason in `docs/app-logic.toml`.
- An editor is part of its app and brings its engine with its pages. The core holds no editor for documents and no engine; it only offers the rich text element of `ui` to every app.
