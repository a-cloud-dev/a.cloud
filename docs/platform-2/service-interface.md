# A new field without a change to the core

Status: what is built is marked **exists**. The permanently running part exists in `crates/runtime/src/service` (the server holds the connections, the part gets only events) and in `crates/engine/src/parts` (which part runs, with which rights). The SDK has it. Connections to other servers and lookups of names exist too (below). Work without a visitor exists as `#[worker]`. Not built yet: other numbers for the limits.

A field such as mail has its own WIT package, `acloud:mail`, owned by the plugin that offers it. Every author uses the same SDK, store, approval and audit. The core gets only general pieces: running permanently and ports (here), webhooks and outside servers (`outside.md`), a schema and role per plugin (**exists**).

## Running permanently

A plugin may have one part that keeps running and holds connections. It stays in the sandbox and has no database, no files and no socket of the machine. For everything with data it calls a **step**: an ordinary function of the same plugin with the usual rights, time limit and transaction. A failed step does not end the connection.

```rust
use acloud::prelude::*;

#[derive(Table)]
pub struct Item {
    pub id: Id,
    #[unique]
    pub code: String,
    pub title: String,
    pub shelf: String,
    pub amount: i64,
    pub reorder_at: i64,
}

#[derive(Table)]
pub struct Scanner {
    pub id: Id,
    #[unique]
    pub key: String,
    pub shelf: String,
}

#[event(about = "The amount of an item changed.")]
pub const AMOUNT_CHANGED: Event<Item>;

fn change(code: String, by: i64) -> Result<Item> {
    let item = Item::query()
        .filter(Item::CODE.eq(code))
        .change(Item::AMOUNT.plus(by))?
        .pop()
        .ok_or_else(|| Error::invalid("no item has this code"))?;
    AMOUNT_CHANGED.publish(&item)?;
    if item.amount <= item.reorder_at {
        scanners::tell(&item.shelf, format!("order {}", item.title))?;
    }
    Ok(item)
}

#[acloud::service]
mod scanners {
    use acloud::prelude::*;
    use acloud::service::{Connection, Heard};

    use super::{Scanner, change};

    #[step]
    fn shelf_of(key: String) -> Result<Option<String>> {
        let scanner = Scanner::query().filter(Scanner::KEY.eq(key)).first()?;
        Ok(scanner.map(|scanner| scanner.shelf))
    }

    #[step]
    fn take(code: String) -> Result<i64> {
        change(code, -1).map(|item| item.amount)
    }

    #[port(7400, secure)]
    async fn scanner(mut scanner: Connection) -> Result<()> {
        let Some(key) = scanner.line().await? else {
            return Ok(());
        };
        let Some(shelf) = shelf_of(key).await? else {
            return scanner.send("unknown scanner\n").await;
        };
        scanner.identified()?;
        scanner.listen(&shelf)?;
        scanner.send(format!("ready {shelf}\n")).await?;
        while let Some(heard) = scanner.next().await? {
            let answer = match heard {
                Heard::Line(code) => match take(code).await {
                    Ok(left) => format!("left {left}\n"),
                    Err(error) => format!("error {error}\n"),
                },
                Heard::Told(news) => format!("{news}\n"),
                Heard::Missed => "look again\n".to_owned(),
            };
            scanner.send(answer).await?;
        }
        Ok(())
    }
}
```

**Working without a visitor.** `#[worker]` marks a function of the permanent part that runs without a connection, for example one that sends what waits; `#[worker(8)]` runs eight at once (**exists**).

- A worker hears `tell` like a connection does: `news.listen("outbox")`, then `news.next(MINUTE).await?` waits for news, but a minute at most. News is a hint, so the worker asks the database with a step each time.
- One that ends with an error or panics starts again after 1, 2, 4 seconds and so on up to 5 minutes. What failed stands on the health page, at the connections of the app, and goes away once the worker has run for a minute.
- An update, switching off and removal ask it to end (`news.is_ending()`). What it has not recorded by then counts as not done.
- Workers run on every node. Which one takes a piece of work is decided by a step that claims it with a time limit, so the work of a node that died is taken again. **A letter can then go out twice**: when the node dies between sending and recording. The guide of the SDK shows the claim and how to keep this rare.
- `[[workers]]` with a `name` in the manifest comes from the code. An app with workers needs no port and no permission for them: what a worker does goes through steps and connections, which have their own. At most 64 workers per app and node.

**Telling connections.** A connection says what it listens to, up to 100 names. `tell` names one of them, leaves after the changes are saved, carries at most 4 KiB and reaches the connections on every node. It is a hint, not a store: a protocol that must lose nothing listens first, then reads the state with a step. If a node may have missed something, its connections hear `Missed` and read again. In the interface it is `tell` of `acloud:platform/live`, so an app needs that permission (**exists**).

**Bytes.** Beside `line()` there are `line_up_to(n)`, `bytes(n)` for an exact number, `within(time)` for a limit on any of them, and `send` for text and bytes. `send` waits until the other side has taken the data. What waits is bounded, so a slow reader slows only itself.

**Encryption.** The server does it with its own certificate; no plugin sees a private key (`PLUGIN_TLS_CERT` and `PLUGIN_TLS_KEY`; a renewed file is read by itself). Without a certificate a port with `"always"` or `"later"` stays shut and the health page says so. `secure` in `#[port]` starts encrypted, `client.secure("OK, encrypt now\n").await?` switches later. The last plain answer ("OK, encrypt now") and the switch reach the server as one step, so a client may send its first encrypted bytes at once. Bytes that arrived before the switch are thrown away, so nobody can smuggle a command in front of it. The server stops handing them over the moment the plugin asks for the switch.

**Browsers stay out.** A browser sends the cookies of the cloud to every port of its host. So no port of an app speaks with one: encryption is refused to a client that offers `h2`, `h3`, `http/...` or `spdy/...` (ALPN), at once and after `secure`; a connection on a port without encryption whose first bytes are an HTTP request or the start of TLS is closed before the plugin reads anything. Nothing a plugin sends may begin like an answer of the web either, with or without encryption: `http` within the first 5 bytes, `http/` or `icy ` within the first 17, blank lines before them not counted. The server holds such a start back until it knows, at most as long as the plugin keeps sending, and closes the connection. This also cuts a greeting of another protocol that has these letters that near its start, such as `220 http...`: put a name or other words first. Ports 22, 80, 443, 5432, the database's and the server's own cannot be asked for, and an installed app that holds one of them does not start and the health page says why. If the certificate is also valid for the address of the cloud, the health page says so.

**Fair shares.** Strangers get at most three quarters of an app's places; the rest is for signed-in people and the addresses they signed in from. The permanent part computes at most half of each second, and all parts of all apps together at most half of the cores, at least one; beyond that they are slowed, not ended. A part that computed less than a twentieth of a second in the current second does not wait for the shared bound.

**Ports.** The SDK writes `[[ports]]` with `name`, `port` and `encryption` (`"always"`, `"later"` or `"none"`) into the manifest; ports or workers and a permanent part belong together, one without the other is refused (**exists**). A port is an ordinary permission: the administrator reads "Accept connections from outside on port 7400" at the installation, an update that adds a port or gives up its encryption asks again (a port that does not always encrypt is asked for as "also without encryption"), and a port turned off stays off through updates, also when the update changes its encryption (**exists**). A port has one owner: a second plugin is refused, naming the first, already in the install dialog; if the first gives it up, it does not come back by itself (**exists**). Choosing another outside port comes later. `PLUGIN_PORTS_HOST` names the address of the machine to listen on, normally all of them. In a container the port is added to the Compose file once. TCP only: the engine cannot publish UDP. A port that is already in use, does not open, and the health page says so. The ports of the server itself are refused in the install dialog (**exists**).

**Behind a proxy.** A proxy or load balancer that passes TCP on hides the address of the client: all clients then look like one, share the 20 places of one address and lie in the zone of the proxy. Publish the ports of plugins directly. The PROXY protocol is not supported; if it comes, then only from addresses an administrator entered as proxies.

| Limit, per node | Value | What happens |
| --- | --- | --- |
| Connections of one plugin | 2,000 | Refused before the plugin sees it |
| Connections of one address that have not said who they are, at all plugins together (IPv6: one /64) | 20 | Refused before the plugin sees it |
| Silence before the first data, encryption included | 10 s | Closed before the plugin sees it |
| Silence later | 30 min; the plugin waits shorter with `.within(..)` | Closed |
| Line | 8 KiB, up to 1 MiB with `line_up_to` | Error to the plugin |
| Data waiting to be sent | 64 KiB, at most 30 s | Closed |
| Messages of `tell` waiting | 64 | Dropped, then `Missed` |
| Received data of all connections the part has not taken | 8 MiB | The server reads no further |
| Data of all connections and steps waiting to leave | 16 MiB | The connection that asks for more is closed, the step is refused |
| Steps | 8 at a time (16 of all plugins together), 2,000 waiting, 1 MiB of input | Refused |
| Passwords being checked | 4 at a time, 200 waiting, 10 of them from one address | Refused |
| Time until a connection has said who it is | 5 min | Closed |
| Events waiting for the part | 32,768 | From half on nobody new comes in; a part that itself causes them is stopped |
| Connections of all plugins | 8,000, a quarter of them only for people who are signed in and for further connections from their address | Refused before the plugin sees it |
| Orders waiting for one connection | 1,024 | Closed |
| Permanent parts of all plugins | 32 | The next one does not start and says why |
| Memory of the part | 64 MiB | The part ends and starts again |
| Memory really used by all parts together | Half of what all plugins may use, so 256 MiB of 512 MiB on a server with 1 GiB | The next part does not start, a part that needs more ends; both wait until there is room, and the health page says so |

A connection has said who it is after `sign_in`, or when the plugin calls `identified()`. After a sign in it no longer counts as a stranger. After `identified()` alone it stays open past the 5 minutes, and it stops counting only if somebody has signed in with an account of the cloud from the same address since the part started, so an office behind one address is not locked out while a plugin cannot free strangers itself. The connections of an app's own accounts, which the server cannot check, therefore count as strangers of their address, 20 at most. A plugin that forgets the call stays at the stricter limits: its connections end after 5 minutes. A mail server that takes letters from strangers calls it as soon as a recipient is accepted. The administrator can change the numbers at the port. The values are proposals; the measurement decides about the first and the last.

### Whose rights

A line server with sign-in, complete. It is the example of the guide of the SDK ("A part that keeps running").

```rust
use acloud::prelude::*;

#[derive(Table)]
pub struct Note {
    pub id: Id,
    pub owner: String,
    pub text: String,
}

#[acloud::service]
mod notes {
    use acloud::prelude::*;
    use acloud::service::Connection;

    use super::{NewNote, Note};

    #[step]
    fn keep(text: String) -> Result<()> {
        let owner = me()?.id;
        Note::insert(NewNote { owner, text }).map(|_| ())
    }

    #[port(7500, secure)]
    async fn notes(mut client: Connection) -> Result<()> {
        client.send("name and password\n").await?;
        let line = client.line().await?.unwrap_or_default();
        let (name, password) = line.split_once(' ').unwrap_or_default();
        let Ok(person) = client.sign_in(name, password).await else {
            return client.send("no\n").await;
        };
        client.send("welcome\n").await?;
        while let Some(text) = client.line().await? {
            keep(text).by(&person).await?;
            client.send("kept\n").await?;
        }
        Ok(())
    }
}
```

- A step has no person, like a job. It may use the plugin's own tables and blobs, events, jobs, notifications, secrets and `fetch`, as far as granted. `me()` answers the plugin itself with `is_service`; an error is everything that belongs to a person: files, calendars, address books, `allowed_to`.
- `let person = connection.sign_in(name, password).await?` accepts only an app password the person made for this app, never the account password and never a password made for syncing or for another app (**exists**). All of them get the same plain answer. If somebody uses a real password of theirs that was made for something else, their security page says "Mail needs its own password" with a button to make one (**exists**). The server counts failed attempts per name and address. The plugin gets a handle, not a token.
- A connection itself has no data: a call of the platform outside a step answers with an error that says to write a step, and the part goes on (**exists**).
- `take(code).by(&person).await` runs the step for this person, and `me()` answers. The server asks before **every** such step whether the app password, the person and their access to the plugin are still valid. If it cannot ask, the answer is no.
- When one of them is withdrawn, the server closes the connection by itself, also a quiet one, on every node. A handle is worthless after its connection is closed.
- What remains: one part holds the connections of many people, and the password typed into a connection passes through the plugin. One made for the app opens nothing else, but a person can still type in another one by mistake, and the plugin sees it before the server refuses it. A mistake in the plugin can use the handle of another connection of the same plugin. The server cannot see that; each handle still reaches only what its person may do.

### Connections to other servers and names (**exists**)

A permanent part opens connections as well, for example to deliver letters. The part never resolves a name and never holds a socket.

```toml
[connects.delivery]
ports = [25]
hosts = "any"
why = { en = "Delivers letters", de = "Stellt Briefe zu" }

[lookups]
why = { en = "Finds the server of a recipient", de = "Findet den Server eines Empfängers" }
```

- **Rights.** One per port for "any server" and one per port and pattern for named hosts, off until the administrator allows them: "Connect to any server on the internet on port 25". Asking for more asks again. Looking up names is a right of its own, because a name can carry data out. The rights are asked for at each connection and lookup, nothing is remembered. A withdrawn right, switching off and removal close open connections on every node.
- **Addresses.** The server looks the name up once, drops every address that is not public (private networks, this machine, link-local, metadata) and connects to one of the rest. There is no second lookup in between that could answer differently. Refused before any lookup: addresses instead of names, names without a dot, endings of private networks such as `.local`, `.internal`, `.lan` and `.home.arpa`, `.onion` and names that are not ASCII. `127.0.0.x` is shown, because block lists answer with it, and is still never connected to.
- **Public addresses that are near.** Also refused are the addresses of the network interfaces of this machine and every network that lies directly on them, read again every 60 s, the addresses the public name of the cloud leads to, and the networks an administrator lists under "Network & zones". An address inside another form (IPv4-mapped, 6to4, NAT64) counts as the address inside. While the own addresses are not known, nothing is connected. **Not recognized by itself:** in a container the interfaces show only the bridge, so the public address of the host is refused only if the public name leads to it, and other public addresses of the own network only if the administrator lists them. At a hoster the neighbours in the same network are refused too. The same check holds for every request an app sends with `[fetch]` and to a server an administrator entered as public, before the connection and again at the address that answered. A server entered as part of the own network is the decision of the administrator and is reached. Webhooks only come in, so there is nothing to check there.
- **What a part learns about the inside.** A name that leads only to refused addresses answers like a name that does not exist; the server log says why. A name in the search domains of the server that leads to a private address is a name of the inside: its TXT is denied and a PTR answer leaves it out. Other names there are answered as usual, because a cloud often lives at the mail domain of its company. The other record types of inside names are answered, without refused addresses. The text of a failed lookup is always the same, the detail is in the log.
- **Encryption.** The server does it, from the start or later on the same connection. `Any` takes every certificate, `Verified` only a valid one for the name that was connected to. A failed switch ends the connection.
- **Answers.** "No such record" is an answer, "nobody could say" is an error to try again. Each answer says how long it holds. Servers for letters come by preference, equal ones in a new order each time, and a domain that takes no letters says so.
- **Limits per plugin and node.** 100 connections, 10 to one address, 30 s to connect, 10 minutes of silence; 100 lookups at once, 10 s each. On top a pace: 100 connections at once and then 10 per second, 500 lookups at once and then 50 per second, counted in memory before the database is asked. Both parts of an update and every start of the part have one share together. The connections count within the 8,000 of all plugins.
- **Signing in.** `connection.send_secret("mailbox:7", SignIn::Plain("anna"))` sends a kept key without the part seeing it. The server writes the whole line, for `PLAIN` and `LOGIN` of SMTP (`AUTH`) and IMAP (`AUTHENTICATE`). The key goes only to the way, name and port it was set for, over a connection opened to that server with `Verified`, once, and only right after the server asked. Before that the app may only greet, one command at a time: the greeting of the server and the whole answer to each command have to be read before the next one is sent, before and after `STARTTLS`. Anything else, also a refused `AUTH` or two commands sent together, means no key on this connection. Three keys that are not there end the tries on a connection as well. The right to connect and to secrets and the account of the person are read from the database at that moment. The log names the app, the name of the key, the id of the person it belongs to, the way, the server and the port, never the key itself or the user name. **What it cannot stop:** whoever runs the server learns the key and can hand it on. A server that sends the key back shows it to the app as well. The answer is not searched for it: the app chooses the user name and the word before a command, a server repeats both, and whether the search found something would tell the app if its guess is right. Every worker and job of the app can sign in with the key of any person by its name: the promise is that the app cannot read a key, not that only this person can use it. They can remove it too, never set or replace it; of all people only its owner can. The app also sees the key once, when the person types it. Missing: the IMAP command `LOGIN`, `XOAUTH2`, `CRAM-MD5`, and servers in the own network.
- **During an update** the old part keeps what is open and opens nothing more; its attempts answer "try again", because the approved rights belong to the new version.
- **Missing.** Answers are not checked for DNSSEC, `is_authentic` is always false, so DANE is not possible yet: it also needs a trust in a given key. For MTA-STS the plugin reads the policy itself over 443 with `Verified`, because `[fetch]` knows only fixed hosts. A relay in the own network, entered by the administrator, belongs to `[servers]` and is not built.

### Update, switching off, several nodes

- **Update.** The new part starts and reports ready, then takes new connections; the port belongs to the server and stays open. In the old part running steps finish, new ones are refused, because the tables have already changed. Its connections are asked to end one after the other in the first 5 s and have until 10 s to finish, then they are cut; clients connect again (**exists**). A version whose part cannot start is refused before it is installed. If it fails only on one node, the old part ends there too, because its steps no longer fit the tables, and the new one is tried again.
- **Stopping the server.** Nobody new comes in, every connection is asked to end at once, and steps still run, for at most 10 s (**exists**). With the SDK, `line()` answers `None` when nothing was begun, so quiet connections end immediately.
- **Switching off or taking the port away.** Connections close at once.
- **Several nodes.** The part runs on every node, and a connection stays on the node where it arrived. The memory of the part is not shared: what matters is in the tables.
- **Watch.** Each round of events has a limit of computing and of 10 s. An endless loop, a part that only sleeps, an error or too much memory end it. It starts again after 0.1 s, then after pauses that double up to 60 s. After ten failures in a row it stays off, and the health page says why. Waiting because too many parts are running is no failure: the part begins as soon as another ends (**exists**). Switching the app off and on starts it again. Ten minutes without a failure start the count again.

### How a second node hears of a switch

A node checks the active version before every call. A part that gets no call would never find out, so it has a notice of its own.

Every node follows the channel `acloud_plugin_rights`, asks for the revision every 500 ms even without a notice, and trusts what it holds for 3 s at most (`fast-calls.md`). The keeper of the permanent parts is woken when that revision changes. Then it compares what runs with what should run and asks about every open connection again (**exists**).

| What the node hears | What it does |
| --- | --- |
| Another version is active | Loads it, starts the new part, closes the old one as in an update |
| It cannot load the new version | Ends the old part, opens no port, shows the reason, tries again after 30 s like today |
| Plugin off, port or right taken away, access of a person withdrawn, account disabled | Closes the connections concerned at once |
| App password deleted, zone changed | The same |
| Lease lost | Asks the database directly instead. If no answer has come 4 s after the last good one, every connection closes and the ports shut until it answers again |

Two versions side by side:

- After the switch is saved, a node that has not confirmed it may run steps of the old version for at most 3 s, normally under half a second. The administrator's request waits for the confirmation.
- The tables change shortly **before** the switch is saved, because the migration runs first. In that moment the old version works on the new tables, on every node.
- Both are true for every function of a plugin, not only for the permanent part. Therefore the same rule holds: a migration must leave the version before it working. An update whose migration removes or tightens something the running version uses is refused (**exists**, `capabilities.md`).

Tested with two nodes on one database and quiet connections on both: a switched-off and a removed app, a withdrawn port, a deleted app password, a disabled account and a closed zone each close them within 4 s, without a call (**exists**).

### Where the sandbox does not carry it

- Media of calls need UDP and many threads. They stay an outside server.
- A Rust server built on tokio does not run as it is. Its author keeps the protocol code and writes the connections with the SDK.
- Lookup of DNS records is missing in the sandbox; the server does it for the part.

The server holds the connections, not the sandbox: in a trial this was faster, and the other way broke off under 200 busy connections. A native program beside the sandbox is not built.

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

## Versions and several providers

- A consumer imports `acloud:mail/mailbox@1.2.0`. This accepts every 1.x from 1.2 on; below 1.0 the minor version must match (**exists**). That is the version range, there is no second syntax. A provider may export two major versions at once.
- Choosing a provider for an app replaces the earlier approval (**exists**), so the resolver's "ambiguous" does not reach a person. Until the next generation is active the app gets `unavailable`. A page to choose one default provider per interface is not built. Changing the provider does not move data.
- A subscription names the interface as its `source`, not the provider: `source = "acloud:mail/mailbox"`. The app must import the interface. The event follows the chosen connection and stops when it is revoked; the app sees the interface as the source (**exists**).
- `peers.optional` takes an extension or an interface (**exists**).
- `[[needs]]` in an app may name a provider; the store offers to install it in the same step (not built).
- An optional import without a provider leaves the app running. If the function returns the platform's `error` type, the app gets `unavailable` when the provider is missing, starting, off or failed, and `denied` when refused (**exists**). A function without this type still ends the request, and so do a spent budget, a deadline, a cancelled request, an open transaction and a call that enters the caller again.

## Transactions

No transaction spans the core and a plugin. Quota and "is this person active" are asked directly before the write; the event `person.removed` and a sweep repair the rest. A blob crosses a call only if its owner offers it to the direct neighbour for this request (not built).

What remains open to a bad plugin: it can use everything in its own field, and it sees every password somebody types into its port. A password made for the app opens only this app; one made for syncing opens the files, so the person should withdraw it if they typed it there. A signature says who built it, not that it is harmless.

## Time

Planned, not built: every point in time in an interface is one named type `moment`, microseconds since 1970 in UTC as `s64`.

## Cost

Calls to another app count against 256 calls to plugins per request, not against 10,000 to the platform, and they are refused while a transaction is open. Apps read in batches and call after `save()`.
