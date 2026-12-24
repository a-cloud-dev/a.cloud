# Roadmap

## Now: core

Files, sharing, trash, versions, search, users, groups, admin, Nextcloud client sync, web app.

## In progress: identity

Single sign-on through OpenID Connect, two-factor, passkeys, sessions, audit log. No LDAP: directories connect through an identity provider.

## Mail: our own server

Decision of the owner, 2026-12-16: a.cloud gets its own mail server, part of the suite and built on our framework like WebDAV and Matrix. It replaces the earlier plan of a Stalwart fork. Stalwart is the reference for behaviour and for security, not a component. Receiving, submission and IMAP are built (`crates/mail`); the brief with what is still open is `docs/mail.md`.

- Stalwart is the reference, its free parser crates are the building blocks.
- Must work with Thunderbird and Outlook, next to Apple and Android.
- One account syncs mail, calendar, contacts and tasks. Address books belong to the Contacts plugin, which answers CardDAV itself; calendars and tasks belong to the Calendar plugin, which answers CalDAV itself.
- Chat (Matrix, `docs/chat.md`) and calls (optional LiveKit service) are served to Matrix clients.
- Open for the owner: how far Outlook support goes beyond IMAP, and whether code under AGPL-3.0-only may be taken in.

## Apps as plugins

The built-in web pages for wiki, projects, calendar, contacts, chat, meetings and mail are removed. They come back as plugins from the store. The server keeps files, office, search, store, administration, IAM, notifications, the assistant and the protocol servers. `nextcloud-parity.toml` tracks the rest.

## Later

- Confirming an address by a mailed link, once the server can send system mail; until then an administrator confirms it in the user list.
