# Roadmap

## Now: core

Files, sharing, trash, versions, search, users, groups, admin, Nextcloud client sync, web app.

## In progress: identity

Single sign-on through OpenID Connect, two-factor, passkeys, sessions, audit log. No LDAP: directories connect through an identity provider.

## Apps as plugins

The built-in web pages for wiki, projects, calendar, contacts, chat, meetings and mail are removed. They come back as plugins from the store. The server keeps files, office, search, store, administration, IAM, notifications, the assistant and the protocol servers. `nextcloud-parity.toml` tracks the rest.

## Later

- Confirming an address by a mailed link. The server can send messages, the link is not built; until then an administrator confirms it in the user list.
- Notices for groups and team folders: when a group is given a file or a team folder, each member is told once, not the one who shares and not who has it already. Today only a person who is given a file directly is told.
- Sign-in: keeping the count of failed attempts when an app password succeeds; one answer under single sign-on only, whether or not the password was right; unlinking single sign-on only while another way to sign in remains.
- The live stream of changes: its clock after the computer was suspended.
- Apps give the words of a file, so that `crates/extract` can go:
  1. An app names in its manifest the kinds of files it reads (PDF: the PDF app, DOCX, XLSX and PPTX: Office), open to every author.
  2. The host calls it with the file and gets the words back, with limits for time, memory and length. It runs once per content, and the words are kept as today.
  3. The app takes the place of `Documents` behind the trait `Reader` in `crates/core/src/sources/words.rs`. Nothing else in the search changes.
  4. Without the app a file is found by its name. Installing the app reads the files that are already there, removing it takes their words out of the index.
  5. Mail and Wiki use the same way for attachments and delete their own readers. The code an author writes is shown to the owner before it is built.
