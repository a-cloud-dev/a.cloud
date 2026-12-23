# Providers: a new field without a change to the core

Status: agreed design. Built parts are marked **exists**. Mail is the case.

A field such as mail has its own WIT package, `acloud:mail`, owned by its provider. A provider is an extension from the store that exports it. It is a sandboxed plugin (**exists**) or, where connections stay open, a native program. Both use the same package, generation, connections, approval and audit. There is no second mechanism.

## One package, one difference

A native provider is a normal signed package with two additions:

- `entry` stays a WebAssembly component. The SDK generates it from the WIT: it exports `acloud:mail/*`, imports the platform interfaces used, and every function in it traps. The engine reads the types from it as for any plugin, so admission, version check, graph, digest and rollback stay as they are.
- `[native]` names one program per target, such as `native/x86_64-unknown-linux-musl`.

After the broker has checked caller, connection, digest and budget, it runs the call in a store or sends it to the program. Only this last step is new.

| Step | How |
| --- | --- |
| Sign | The Ed25519 signature over the package covers the program. An authority needs a second, separate trust to deliver native programs. No setting and no developer switch of a release build goes around it |
| Install | By an administrator, who sees "runs outside the sandbox", the ports and the outgoing connections. Migrations run through the plugin SQL host (**exists**) |
| Start | The server writes the program for its target to the data directory, checks its digest and starts it as a confined child with an empty environment. The channel is a socket pair handed over at start, so there is no address and no password to steal. The child inherits no other open file of the server |
| Watch | A question over the channel every 10 s. After a crash: restart with growing pauses. State and the last log lines are on the page of the extension |
| Update | The new program starts and reports ready before the generation switches. Then the old one closes its ports and finishes its calls, and the new one opens them. Mail programs reconnect. If it is not ready, the old one stays |
| Switch off | The next call is refused, the program is stopped |

Values travel as `postcard`, already in our lock file. The server encodes and decodes along the types of the component, so a wrong answer is an error and never a wrong type. The program uses Rust types from the same WIT generator as the SDK.

## What the core learns from the manifest (**exists**)

```toml
[[provides]]
interface = "acloud:mail/mailbox"
reads = ["threads", "messages", "open-part"]
changes = ["mark", "move-to", "remove"]
personal = true
title = { en = "Read and organise your mail", de = "Deine E-Mails lesen und ordnen" }
text = { en = "Sees your messages and can move and delete them", de = "..." }

[[events]]
interface = "acloud:mail/mailbox"
name = "changed"
subject = "person"
text = { en = "Learn when mail changes", de = "..." }
```

- Admission compares the lists with the component. An exported field interface without `[[provides]]` is refused, and so is a function in neither list or in a list without being exported. Interfaces of the engine (`wasi:`, `acloud:platform/`, `acloud:broker/`, `acloud:http/`, `acloud:page/`) need no entry, `plugin:<id>/…` may have one.
- The text of an event is a table of languages, also for events without an interface. English is required.
- The consent for a consumer shows these texts with the name of the provider, and "Only reads" when `changes` is empty. It describes the whole interface, not only the functions the consumer imports. `personal` feeds the warning about personal data together with internet access.
- An approval holds for both digests. An update that turns a reading function into a changing one, adds one or starts to show personal data is asked again. The audit entry of an approval names the functions, `personal` and the provider that was replaced.
- `capabilities.rs`, `PLATFORM_EVENTS`, two SQL files, `engine.ts`, `adminEngine.ts` and `permissions.ts` lose their mail, chat, calls and collection entries together with each field (not built).

## Versions and several providers

- A consumer imports `acloud:mail/mailbox@1.2.0`. This accepts every 1.x from 1.2 on; below 1.0 the minor version must match (**exists**). That is the version range, there is no second syntax. A provider may export two major versions at once.
- Choosing a provider for an app replaces the earlier approval (**exists**), so the resolver's "ambiguous" does not reach a person. Until the next generation is active the app gets `unavailable`. A page to choose one default provider per interface is not built. Changing the provider does not move data.
- A subscription names the interface as its `source`, not the provider: `source = "acloud:mail/mailbox"`. The app must import the interface. The event follows the chosen connection and stops when it is revoked; the app sees the interface as the source (**exists**).
- `peers.optional` takes an extension or an interface (**exists**).
- `[[needs]]` in an app may name a provider; the store offers to install it in the same step (not built).
- An optional import without a provider leaves the app running. If the function returns the platform's `error` type, the app gets `unavailable` when the provider is missing, starting, off or failed, and `denied` when refused (**exists**). A function without this type still ends the request, and so do a spent budget, a deadline, a cancelled request, an open transaction and a call that enters the caller again.

## What a native provider may reach

It has no more rights at the broker than a sandboxed plugin. It calls `acloud:platform` interfaces over its channel, each granted, for the person of the current call or as its own service identity.

| Part | Rule |
| --- | --- |
| Files | None, except what the manifest declares and the administrator sets, for mail the certificate directory. Landlock as for our converters; without Landlock it does not start |
| Network | Only declared ports: mail listens on SMTP and IMAP and connects to 25, 53, the relay and the database. Landlock limits ports, not addresses. The consent says so |
| Database | Its own schema and login role, which sees no table of the core or of another plugin (role pattern **exists**). It connects directly, because IMAP needs it |
| Blobs | Through `blobs`, counted for the person. A blob crosses a call only if its owner offers it to the direct neighbour for this request. This is missing for sandboxed plugins too |
| People signing in | New general interface `sign-in`, native only: checks an app password and returns a session. Account passwords are refused. The session is asked again before every command, never cached |
| Search, notifications, events, live, jobs | The existing interfaces. The provider writes to an outbox table in its transaction and forwards after commit |

No transaction spans core and provider. Quota and "is this person active" are asked directly before the write; the event `person.removed` and a sweep repair the rest.

What remains open to a bad provider: it can use everything in its own field and every app password sent to it. A signature says who built it, not that it is harmless.

Nothing in this way is tied to mail: a later need, such as another listener or a device, would be one more declared and granted entry of the same kind.

## Time

Every point in time in an interface is a `moment`: microseconds since 1970 in UTC as `s64`, one named type in the shared types. The general interfaces change to it, and each field uses it from its first version. `xtask` refuses a bare integer field whose name says a time (`at`, `*-at`, `since`, `start`, `end`). Not built.

## Cost

Measured on 2026-12-23 on an Apple M4 with 10 cores and macOS, release build, one call at a time, load average about 7 of 10. Two rounds of 500 requests with 20 calls each; the worse round is shown. Time in µs for one call from a sandboxed app, median and 95th percentile.

| Answer | Host call, first | Host call, repeated | Sandboxed provider, first | Sandboxed provider, repeated | Socket pair, first | Socket pair, repeated |
| --- | --- | --- | --- | --- | --- | --- |
| One number | 2.8 / 3.7 | 0.6 / 0.9 | 11.1 / 12.8 | 2.0 / 2.3 | 25.6 / 31.2 | 21.1 / 25.6 |
| 100 messages | 40.5 / 45.7 | 36.8 / 37.5 | 64.6 / 71.5 | 53.6 / 57.8 | 109.5 / 123.0 | 105.1 / 117.8 |

"First" is the first call of a request, "repeated" every later one. The limit for the small call was 100 µs.

Not covered: the rights check against the database, for which the program used a fixed answer; the database behind the provider; answers larger than 100 short messages, where `postcard` and copying grow with the size; many calls at once and a busy machine; Linux, where the server runs. The socket path was measured behind a platform interface with a simple child process, because the native step does not exist yet.

Two consequences for apps: calls to mail count against 256 calls to plugins per request, no longer against 10,000 to the platform, and they are refused while a transaction is open. Apps read in batches and call after `save()`.

## Borderline files

| Part | Decision |
| --- | --- |
| Mail rules, vacation, signature | Provider: they act at delivery and submission |
| Threads | Provider: part of the mailbox state |
| Chat bell | Provider decides who, `notifications` delivers |
| Free times | Calendar provider |
| Notes on the home page | Core: they are about backup and the system |

## Proof

1. An example field in the SDK, a stock of goods: one sandboxed provider with tables and an event, one consumer with a page. It is installed on an unchanged server.
2. The same field from a native provider. The consumer is not rebuilt.
3. Tests: a crash, a revoked connection and a revoked session take effect at the next call; the role reads no foreign table; the program opens no undeclared file or port.
4. `xtask` refuses names of fields in the core, the platform crate and the web part.

## Order

1. Manifest, consent, admission, audit, typed failures, offered blobs, example field.
2. The server's own database role.
3. The native step, `sign-in`, `sql` for programs.
4. Mail, then chat and calls, calendar, contacts. Each step deletes the old way in the same commit.

## Decided

- **The core cannot read provider tables.** The server runs under a database role without rights on their schemas. Only installing and migrating use the strong role.
- **One process tree.** The mail program is a child of the server. A restart of the server closes mail connections: mail programs reconnect, and other mail servers try again later.
- **Ports in a container.** Installing from the store cannot open ports of the host. The administrator adds them to the Compose file once; the page of the extension shows the lines.
