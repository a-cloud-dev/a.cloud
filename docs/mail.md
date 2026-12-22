# Mail: our own server inside a.cloud

Decision of the owner, 2026-12-16: an own mail server bundled in the suite, guided by the code of Stalwart because it must be really secure, built with Laravel Rust as the framework. No Stalwart process and no fork. This file is the brief of that day. Built since: receiving SMTP, submission and IMAP (`crates/mail`, `acloud mail:serve`) with the storage in `crates/core/src/mail` and the administration under Admin, Mail; see `docs/mail-smtp.md`, `docs/mail-security.md`, `docs/mail-relay.md` and `docs/mail-clients.md`. There is no web mail page: it comes as a plugin from the store. Read `AGENTS.md` first, then this file, then `docs/services.md`.

## Shape

- `crates/core`: mailboxes, messages, flags, queue, rules, all SQL. Message bodies lie in our blob store, so quota, backup and deletion cover them.
- `crates/mail`: the protocols. Receiving SMTP, submission, IMAP, later JMAP and Sieve.
- `server`: the Laravel Rust app. Accounts, sessions, app passwords, second factor, limits, audit and administration.
- The framework serves HTTP. SMTP and IMAP are own TCP protocols, so a console command of the same app (`acloud mail:serve`) listens for them, as its own process and container with few rights.
- One calendar and one address book: invitations from mail go into our calendar, recipients come from our contacts.

## The framework's mail support

Laravel Rust has mail and notifications (its `docs/mail.md` and `docs/notifications.md`, 0.3.0). It sends messages of an application to a mail server; it does not receive mail, keep mailboxes or speak IMAP. So it is not the mail server, but it is the way a.cloud itself writes mail: shares, invitations, password reset, security notices. The framework has no SMTP transport of its own (it offers Resend and Amazon SES and an interface for others). Until our server exists a.cloud sends through any SMTP server the administrator enters, with the package `smtp-for-laravel` 0.2 after its source has been read, otherwise with a transport of ours on `lettre`; afterwards through our own. No second way of sending system mail.

## Building blocks

The protocol parsers of Stalwart are separate crates under Apache-2.0 or MIT. We use them instead of writing parsers for hostile input ourselves. Checked on crates.io on 2026-12-16:

| Crate | Use | Licence |
| --- | --- | --- |
| `mail-parser` 1.0 | read messages | Apache-2.0 or MIT |
| `mail-builder` 2.0 | write messages | Apache-2.0 or MIT |
| `mail-auth` 0.17 | SPF, DKIM, DMARC, ARC | Apache-2.0 or MIT |
| `smtp-proto` 0.2 | SMTP commands | Apache-2.0 or MIT |
| `mail-send` 0.7 | delivery to other servers | Apache-2.0 or MIT |
| `imap-codec` 1.0 | IMAP commands | MIT or Apache-2.0 |
| `rustls` 0.23 | TLS | Apache-2.0, ISC or MIT |
| `sieve-rs` 0.7 | filter rules | AGPL-3.0-only |

Code taken from Stalwart itself is AGPL-3.0-only and would bind a.cloud to exactly that version; today we are AGPL-3.0-or-later. `sieve-rs` has the same effect. Both only after a decision of the owner. Files under Stalwart's proprietary licence are never used. Laravel Rust packages found so far are clients and senders, none is a mail server.

## Goal: one account, everything in sync

A person adds one account to Outlook, Thunderbird, Apple or Android and gets mail, calendar, contacts and tasks. There is exactly one calendar, one address book and one task list per person, in our core. Mail never gets its own copy of them.

| Data | Where it lives | Protocols today | Missing |
| --- | --- | --- | --- |
| Calendar | `crates/core/src/calendar`, `collections` | CalDAV, invitations between accounts, free and busy | invitations by mail (iMIP) |
| Contacts | `crates/core/src/collections` | CardDAV, shared address books | people one has written to |
| Tasks | stored as VTODO in calendar collections | CalDAV | reminders, "task from this message" |
| Mail | `crates/core/src/mail` | SMTP, submission, IMAP | JMAP, Sieve |
| Chat and calls | `docs/chat.md` | Matrix, LiveKit as optional service | |

## Mail programs that must work

Thunderbird and Outlook are requirements of the owner, not extras. What each program can do must be checked against its current version before the design is final; the table is the starting point, not evidence.

| Program | Mail | Calendar, contacts, tasks |
| --- | --- | --- |
| Thunderbird | IMAP, SMTP submission, autoconfig | CalDAV and CardDAV, works on what we have |
| Apple Mail, iOS | IMAP, submission, configuration profile | CalDAV and CardDAV |
| Android | IMAP, or ActiveSync in some apps | CalDAV and CardDAV through DAVx5, or ActiveSync |
| Outlook, classic for Windows | IMAP and submission, autodiscover | no CalDAV of its own: needs an Exchange protocol (MAPI over HTTP, or ActiveSync where Outlook accepts it) or a plug-in |
| Outlook, new for Windows, and Outlook for phones | may pass mail and sign-in data through Microsoft's cloud: check, and tell the administrator plainly | Exchange protocols |
| Outlook for Mac | IMAP, EWS | EWS |

Full sync with Outlook is the largest single part. Stalwart v1.3.0 has it under the AGPL in `crates/exchange`: MAPI, EWS, ActiveSync, offline address book and autodiscover, about 108,000 lines. That is the reference for behaviour. Options, to be decided by the owner with a small trial of each:

1. IMAP first, calendar and contacts in Outlook through a CalDAV plug-in. Small, usable early.
2. ActiveSync on our core. Medium, also serves phones. Check which Outlook versions still accept it for foreign servers, and the patent and licence situation.
3. MAPI over HTTP. Complete, by far the most work.

Recommendation: 1 with the first release, then a trial for 2, and 3 only if Outlook users cannot be served otherwise. Design the core so that all of them can read it: stable ids, change numbers per folder, server-side categories and flags.

## How it joins the rest

- **Sign-in**: the accounts of a.cloud, including people who come through an identity provider. Mail programs use app passwords. No second password store, no LDAP.
- **Calendar**: invitations from mail go into our calendar with the scheduling code in `crates/core/src/calendar/schedule`; do not write a second one.
- **Contacts**: recipients come from own and shared address books and the directory.
- **Files, tasks, chat, video**: attachments from files, tasks from messages and meeting links are wishes for the mail plugin and are not built.
- **Search**: mail is part of the platform search.
- **Notices**: the notices a.cloud sends itself use the mail support of the framework, see above.
- **Deployment**: its own process in the private network, see `docs/services.md`.

## Interface

Wish for the mail plugin: looks and works like Gmail, in the one component system of `server/resources/js/ui`, as own app with its own mark. Conversations, labels and folders, dense list with actions on hover, undo send, schedule send, snooze, templates, signatures, several sender addresses, shared mailboxes, keyboard shortcuts, writing window at the lower right that can be enlarged. Show instead of describe: previews of attachments, faces, colours of labels. German and English. The checklist style of `docs/usability.md` applies.

## Rules for using Stalwart

- Read it for behaviour, protocol corner cases, limits and its security fixes. Its changelog lists many real problems of real mail programs: turn the relevant ones into tests of ours.
- Never read or use files under `LicenseRef-SEL`; the public repository mixes them in.
- Do not copy code from it unless the owner has decided the licence question above; note any copied part with its source.
- Its separate parser crates are fine and preferred.

## Must hold before mail is public

- Never an open relay; sending only after sign-in, with limits per account and address.
- TLS, MTA-STS, DANE and TLS reports; SPF, DKIM and DMARC checked on receipt and set on sending.
- Parsers fuzzed continuously; limits for size, nesting, time and connections; SMTP smuggling and command injection as tests.
- An accepted message is never lost: stored durably before the answer, proven by killing the process and the machine.
- Passwords of the account are not used by mail programs when a second factor is on, only app passwords or OAuth.
- HTML of messages is shown sanitised and sandboxed, remote pictures only on request.
- Spam and malware checks; which engine is open.
- Tested against Outlook, Apple Mail, Thunderbird and real exchange with large providers.
- An outside security review before it is recommended for public use.

## Order, each step usable

0. Design of data model and processes, checked against current versions of the programs above; decision on Outlook and on the licence question. Trial: can one message be received, stored and read in Thunderbird?
1. Mailboxes, submission and delivery between accounts of one installation, IMAP with IDLE, CONDSTORE and QRESYNC, autoconfig and autodiscover for mail, import from another IMAP server.
2. Receiving from and sending to the internet: authentication of messages, queue, reports, guided DNS setup for the administrator with live checks, TLS certificates.
3. Invitations by mail, tasks app, attachments as links, Home and search.
4. Spam and malware checks, rules (Sieve), shared mailboxes, aliases, lists, vacation notice.
5. Outlook beyond IMAP, as decided in step 0. JMAP.
6. Retention, legal hold, export.

## Where to start in the code

- `crates/dav` shows how a protocol crate sits on `crates/core` and is mounted in `server`; mail follows that pattern.
- `server/src/console` holds the commands; `serve.rs` is the model for `mail:serve`.
- `crates/core/src/blobs.rs` for bodies, `jobs.rs` for the queue, `throttle.rs` for limits, `identity/audit.rs` for the trail, `backup` for backup: use them, do not build second ones.
- Migrations carry the next free number; SQL only in core; every feature gets an entry in `docs/feature-map.toml` with its test.
- `cargo xtask verify` must pass before every commit. Tests need a PostgreSQL in `DATABASE_URL`.
- Work on a branch of its own. Others work on office documents, chat and sign-in at the same time: stay out of `crates/office`, `crates/matrix` and `identity/oauth`.
- Never test against real mailboxes or strangers' servers; use generated mail and containers on the own machine.

## Ported from mox

Owner decision, docs/mail-security.md 13.5: code may be ported from permissive sources only. For the IMAP server the protocol cases of mox (MIT) were used as a model for tests. Nothing was copied as code: the cases were rewritten against our own test client (`crates/mail/tests/imap/support.rs`, `client.rs`).

| Our file | Source in mox | Commit |
| --- | --- | --- |
| `crates/mail/tests/imap/protocol_cases.rs` | `imapserver/create_test.go`, `delete_test.go`, `rename_test.go`, `append_test.go`, `status_test.go`, `store_test.go`, `expunge_test.go`, `unselect_test.go`, `selectexamine_test.go`, `subscribe_test.go` | v0.0.17, `1c9587665b321199312e11b6a47a0480a9e2750f` |

What the comparison changed in our server: `CREATE name/` creates `name`, `LIST` patterns match `INBOX` case-insensitively, empty `STATUS ()`, `FETCH ()` and bare `STORE n FLAGS` are `BAD`, MULTIAPPEND (all messages or none). Known differences left as they are: mailbox names with `*` or `%` are refused (mox allows them), `SUBSCRIBE` of a mailbox that does not exist is `NO` (core stores subscriptions on mailboxes), `RENAME a a/b` is refused, sequence numbers beyond the mailbox are answered with `OK` and no data, `UTF8=ACCEPT` is not supported.
