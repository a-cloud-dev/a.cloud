# Interfaces, savings and idle memory, on platform2/round-94 (1ff16e36)

I only read; nothing was built or measured. **c** = counted, **e** = estimate. Of `platform2/services` I know only the line counts.

**In short**
- 30 % is not honestly there. Joining and deleting gives about 9,300 lines, 10 % of the 93,178 non-web lines. With every item that needs the owner's word it is about 15,000, or 16 %.
- 60 MB idle is undecided until compiled apps, the bundle cache and the number of processes are measured.

## 1. The interfaces

**One correction to the accepted cut.** `Ctx` holds the rights and `files` needs `Ctx`, but `Rights` lives above in `apps`. So `base` owns a trait `Gate`, and `apps::Rights` implements it.

Reads take `&mut PgConnection`. `Tx` derefs to it, so every read also works inside a write. The table names below are the ones I read; the first commit of each crate must complete them.

### base (owns `settings` and the revision)

```rust
pub async fn begin(db: &PgPool) -> Result<Tx>;
impl Tx {
    pub async fn tell(&mut self, event: &Event) -> Result<()>;
    pub async fn commit(self) -> Result<()>;
}
pub enum Actor { Person(i64), Agent { person: i64, token: i64 }, App { id: String, person: Option<i64> }, Link(i64), System }
pub struct Ctx<'a> { pub actor: &'a Actor, pub gate: &'a dyn Gate }
#[async_trait] pub trait Gate: Send + Sync {
    async fn allows(&self, actor: &Actor, action: &str, on: &[Resource]) -> Result<Vec<bool>>;
}
impl Ctx<'_> { pub async fn require(&self, action: &str, on: &[Resource]) -> Result<()>; }
pub struct Page<T> { pub items: Vec<T>, pub next: Option<Cursor> }
pub struct Ask { pub after: Option<Cursor>, pub limit: u16 }
pub async fn settings(c: &mut PgConnection, keys: &[&str]) -> Result<HashMap<String, String>>;
pub async fn set_settings(tx: &mut Tx, ctx: &Ctx<'_>, values: &[(&str, Option<&str>)]) -> Result<()>;
pub async fn hash(password: String) -> Result<Hashed>;
```

| Call | Promise | Replaces |
|---|---|---|
| `begin`, `commit` | Dropped means rolled back; safe to cancel | `files/transactions.rs`, `begin_locked`, all `db.begin()` |
| `tell` | Arrives only if the commit succeeds | `events.rs` `publish` |
| `allows`, `require` | Asks now, never remembers; one answer per resource, in order | `iam` `decide`, `require`, `held`; `capabilities` `check`, `allowed` |
| `settings` | One statement for any number of keys | `settings.rs`; the SQL in `shares/write.rs:119` |
| `hash` | The only way to a `Hashed`, so no hashing under a lock | `shares/write.rs:164` hashes while nodes are locked |

### people (owns `users`, `groups`, `group_members`, tokens, sessions, rules, `audit_events`, notices)

```rust
pub enum Who<'a> { Ids(&'a [i64]), Names(&'a [&'a str]), Emails(&'a [&'a str]), InGroups(&'a [i64]), Matching(&'a str) }
pub async fn list(c: &mut PgConnection, who: Who<'_>, ask: Ask) -> Result<Page<Person>>;
pub async fn add(tx: &mut Tx, ctx: &Ctx<'_>, new: &[NewPerson]) -> Result<Vec<Person>>;
pub async fn change(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], change: &PersonChange) -> Result<()>;
pub async fn remove(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], how: Removal) -> Result<()>;
pub async fn groups(c: &mut PgConnection, which: Groups<'_>) -> Result<Vec<Group>>;
pub async fn save_groups(tx: &mut Tx, ctx: &Ctx<'_>, groups: &[GroupChange]) -> Result<Vec<Group>>;
pub async fn sign_in(tx: &mut Tx, proof: Proof<'_>) -> Result<Signed>;
pub async fn signed(c: &mut PgConnection, key: Key<'_>) -> Result<Option<Signed>>;
pub async fn issue(tx: &mut Tx, ctx: &Ctx<'_>, token: NewToken) -> Result<(Token, Secret)>;
pub async fn end(tx: &mut Tx, ctx: &Ctx<'_>, what: Ending<'_>) -> Result<u64>;
pub async fn rules(c: &mut PgConnection, filter: &RuleFilter) -> Result<Vec<Rule>>;
pub async fn save_rules(tx: &mut Tx, ctx: &Ctx<'_>, changes: &[RuleChange]) -> Result<()>;
pub async fn record(tx: &mut Tx, events: &[AuditEvent]) -> Result<()>;
pub async fn audit(c: &mut PgConnection, ctx: &Ctx<'_>, find: &AuditFilter, ask: Ask) -> Result<Page<AuditEvent>>;
pub async fn notify(tx: &mut Tx, to: &[i64], notice: &Notice) -> Result<()>;
pub async fn notices(c: &mut PgConnection, ctx: &Ctx<'_>, ask: Ask) -> Result<Page<Notice>>;
pub async fn read_notices(tx: &mut Tx, ctx: &Ctx<'_>, ids: Option<&[i64]>) -> Result<()>;
```

| Call | Promise | Replaces |
|---|---|---|
| `list` | Unknown ids are missing, not an error | `users/*` `find`, `find_by_username`, `find_by_login`, `list`, `filtered`; `groups.members` |
| `add` | Import, invitation, single sign-on, teams: one insert | inserts in `users`, `identity/sso_sync`, `teams/write.rs` |
| `remove` | `Removal::{Mark, Restore, Purge}`; files go through the use case in `core` | `users/deletion.rs` |
| `save_groups` | Name and members in one change | four writers: `groups.rs`, `sso_groups`, `users/import.rs`, `invitations.rs` |
| `signed` | Person, session and duties in one statement | `credentials`, `sessions.touch`, `must_enroll`, `authenticate*` |
| `end` | One session, all others, or everything of a person | the same deletion in `identity/factors.rs:209`, `sessions.rs:214`, `users/deletion.rs:215`, `security_overview.rs:103` |
| `notify` | Written with the cause or not at all | `identity/notices` and `notifications.rs` |

Factors, passkeys and providers keep one module each: `list`, `add`, `remove`, plus one proof function called only by `sign_in`.

### files (owns `nodes`, `shares`, team folders, locks, uploads, properties, versions, comments)

```rust
pub enum Of<'a> { Ids(&'a [i64]), Path(&'a [String]), Folder(i64), Recent, Starred, Shared, Trashed, Matching(&'a Filter) }
pub async fn list(c: &mut PgConnection, ctx: &Ctx<'_>, of: Of<'_>, sort: Sort, ask: Ask) -> Result<Page<Entry>>;
pub async fn paths(c: &mut PgConnection, ctx: &Ctx<'_>, ids: &[i64]) -> Result<HashMap<i64, Vec<Crumb>>>;
pub async fn usage(c: &mut PgConnection, people: &[i64]) -> Result<HashMap<i64, Usage>>;
pub async fn put(tx: &mut Tx, ctx: &Ctx<'_>, put: &Put) -> Result<Written>;
pub async fn create_folders(tx: &mut Tx, ctx: &Ctx<'_>, below: i64, paths: &[&str]) -> Result<Vec<Entry>>;
pub async fn relocate(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], to: &Target, how: Relocation) -> Result<Vec<Entry>>;
pub async fn mark(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], mark: Mark) -> Result<()>;
pub async fn purge(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<()>;
pub async fn shares(c: &mut PgConnection, ctx: &Ctx<'_>, of: SharesOf<'_>) -> Result<Vec<Share>>;
pub async fn share(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], with: &[Grantee], terms: &Terms) -> Result<Vec<Share>>;
pub async fn change_shares(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], terms: &Terms) -> Result<Vec<Share>>;
pub async fn unshare(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<()>;
pub async fn open_link(c: &mut PgConnection, token: &str, password: Option<&str>) -> Result<Actor>;
pub async fn locks(c: &mut PgConnection, nodes: &[i64]) -> Result<Vec<Lock>>;
pub async fn lock(tx: &mut Tx, ctx: &Ctx<'_>, new: &NewLock) -> Result<Lock>;
pub async fn unlock(tx: &mut Tx, ctx: &Ctx<'_>, tokens: &[&str]) -> Result<()>;
impl Blobs {
    pub async fn store(&self, body: impl Stream<Item = io::Result<Bytes>> + Send, limit: Option<i64>) -> Result<StoredBlob>;
    pub async fn read(&self, hash: &str, range: Range<u64>) -> Result<BlobStream>;
}
```

| Call | Promise | Replaces |
|---|---|---|
| `list` | Sorted and cut in SQL; each `Entry` carries the actor's permissions | `entries.rs` `find`, `children`, `recent`, `starred`, `shared_with`, `trashed`, `search`; `window.rs`; `paging.rs`; `resolve.rs` |
| `paths` | Paths as this actor sees them | `crumbs`, `crumbs_of`, `places` |
| `relocate` | Move or copy, one body | `relocate.rs` twice |
| `mark` | Star, unstar, trash, restore | four functions in `trash.rs` |
| `share` | All or none, with activity and notice in the same `Tx` | `shares/write.rs`, `announce` in `file_shares.rs:69` |
| `open_link` | Gives an actor, after which `list` works as for a person | `link_entry`, `link_children` |

- Uploads keep `begin`, `put_chunk`, `chunks`, `assemble`, `abort`.
- Properties keep a set read and `apply`.
- Versions and comments each have `list`, `add`, `remove`.
- Team folders have `list`, `save`, `remove`.
- All of these follow the same `c`/`tx` and `ctx` shape.

### search (owns the index and its outbox)

```rust
#[async_trait] pub trait Source: Send + Sync {
    async fn visible(&self, c: &mut PgConnection, ctx: &Ctx<'_>, refs: &[Ref]) -> Result<HashSet<Ref>>;
}
pub async fn find(c: &mut PgConnection, ctx: &Ctx<'_>, sources: &Sources, ask: &Query) -> Result<Answer>;
pub async fn touch(tx: &mut Tx, refs: &[Ref]) -> Result<()>;
pub async fn store(tx: &mut Tx, docs: &[Doc]) -> Result<()>;
pub async fn forget(tx: &mut Tx, refs: &[Ref]) -> Result<()>;
pub async fn work(db: &PgPool, limit: u16) -> Result<Report>;
```

- `find` never returns a hit its source did not confirm. It replaces `search`, `search_in_trust`, `search_in_zone` and the app search.
- `store` takes the words the app gives. It replaces `indexing.rs` and `extract.rs`.
- `work` takes and finishes one batch. It replaces `claim`, `complete`, `fail`, `work_until_idle`, `index_now`.

### apps (owns `plugin_*`, component tables, live rooms)

```rust
pub async fn installed(c: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<App>>;
pub async fn plan(c: &mut PgConnection, wanted: &[Release]) -> Result<Plan>;
pub async fn activate(tx: &mut Tx, ctx: &Ctx<'_>, plan: &Plan, allowed: &[Permission]) -> Result<i64>;
pub async fn remove(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[&str], data: KeepData) -> Result<()>;
pub async fn configure(tx: &mut Tx, ctx: &Ctx<'_>, app: &str, values: &Values) -> Result<()>;
pub async fn held(c: &mut PgConnection, people: &[i64], on: &[Resource]) -> Result<HeldActions>;
pub async fn grant(tx: &mut Tx, ctx: &Ctx<'_>, grants: &[Grant]) -> Result<()>;
pub async fn revoke(tx: &mut Tx, ctx: &Ctx<'_>, grants: &[Grant]) -> Result<()>;
impl Rights {
    pub async fn enter(&self) -> Result<View>;
    pub fn hop(&self, view: &View, from: &str, to: &str, interface: &str) -> Result<()>;
}
```

- `enter` gives pages, grants, edges and settings of one revision without a statement while the lease holds. It replaces four questions for the active generation, `component_capability` and `setting()`.
- `hop` compares with the newest revision on every call, so a revocation acts between two calls.
- `activate` fails if the plan's revision is old. It replaces `plan_*`, `activate_*`, `rollback_*` and `set_component_desired_enabled`.
- `held` is the only place for "who may do what on a resource". It replaces the four versions in `iam/plugin/mod.rs:56`, `authorization/listing.rs:7`, `others.rs:10` and `seen_by.sql`.

### A new capability in one place

**Today.** The words `secrets` or `webhooks` stand in 31 Rust and WIT files (**c**). `platform/src/session.rs` names every capability in a `match`, some twice, and `lib.rs`, `reading.rs`, core `capabilities.rs` and the runtime each name them again.

**Target.** One folder in `apps/src/capabilities/`, plus one word in the list:

```rust
#[async_trait] pub trait Capability: Send + Sync {
    const ABOUT: About; // name, wit, words shown to people, reads: &[&str], needs_grant: bool
    type Call: FromValues;
    type Answer: IntoValues;
    async fn call(&self, on: &mut Turn<'_>, call: Self::Call) -> Result<Self::Answer>;
}
```

- `Turn` holds the `Ctx`, the lazily opened `Tx` and the files of the call.
- `ABOUT` feeds routing, the grant check, the read-only check, the permission text and the docs.
- Cost: the WIT file, about 30 lines of declaration (**e**), the rule itself and one test.
- First step: check that `runtime/src/typed.rs` covers resources and streams. If not, `http-client` and `blobs` keep hand decoding.

### Five uses

| Use | Today | After |
|---|---|---|
| **Page of an app** | 35 statements, 17 of them pings (plan). `plugin_pages.rs` `visit` asks flight, `open_page`, `needs_update` and `logo_of` separately | `let view = rights.enter().await?; let page = view.page(app, &ctx)?; runtime.call(&view, page, request).await?`. The core needs only `people::signed`; the rest is the app's own SQL |
| **Folder in the web** | 30 (14); `paging.rs` sorts the whole folder in Rust | `files::list(c, &ctx, Of::Folder(id), sort, ask)` and `files::paths(c, &ctx, &[id])` |
| **PROPFIND** | `propfind.rs:120-151`: resolve, usage, all children, properties, locks, crumbs | `list(Of::Path)`, then `list(Of::Folder)` in pages, written to the client page by page; `locks` and properties as sets |
| **Share a file** | Two handlers with their own rules. Only the web one announces the share, after the commit; `nextcloud/shares.rs` never does. Its listing asks at least three times per share (`:73`, `:231`) | Both call `begin`, `files::share`, `commit`; listing is `shares`, `list(Of::Ids)`, `paths`, `people::list` |
| **App calls the platform** | 21 (10): grant from the database, decode by hand, begin, schema asked twice | `rights.hop(&view, …)` in memory, then `C::call(&mut turn, args)`; only the rule's own SQL |

### Where the framework is better

I did not read the source of laravel-rust 0.3, so check each against its docs:
- **Admin check:** route middleware, instead of `denied()` pasted into eight handlers in `groupfolders.rs`.
- **Error answers:** mapping in `with_errors`, instead of `failed()` and the matches in `nextcloud/shares.rs`.
- **Routes:** one admin group with one default body limit, instead of seven groups.
- **Lock file:** it already contains framework crates for cache, notifications, queue and client. Try the last two before keeping our own.

## 2. Where 30 % goes

| Part (lines) | Joinings and deletions | Saved | Risk |
|---|---|---|---|
| **core** 39,493 | Squash 117 migrations into one schema | 1,900 e | Low; compare schema dumps; needs no kept installation |
| | Double read methods in `files/*`, `users/*`, `teams/*`; one `list` | 800 e | Middle; visible order and errors |
| | Capability rules and `platform` decoding joined | 500 e | Middle |
| | "Who may do what" once; "live member with grant" once (7 places) | 300 e | **High**, security; tests first |
| | Two notice systems, token endings, group writers | 250 e | Middle |
| | `search/extract.rs` (owner agreed) and app search on `find` | 300 e | Low |
| | Loops to sets in `others.rs`, `guards.rs`, `indexing.rs`, `deletion.rs` | 250 e | Middle |
| **server** 28,924 | Mirrored types: six view files, 1,019 c | 700 e | Low; needs the rule change below |
| | `plugin_watch`, rooms, feed, pace, live: 1,056 c | 250 e | High; live behaviour |
| | Nextcloud handlers on shared rules and errors | 200 e | Middle; compat tests |
| | `ai/tools_files.rs` and `mcp/suite.rs`: same two tools twice | 100 e | Low |
| | S3 signing with `hmac` and a date crate | 90 e | Low |
| | Admin routes; process-wide override in `config/cluster.rs` | 110 e | Low |
| | Handlers shrunk by `Ctx`, `Tx`, one error | 1,200 e | Middle; my least certain number |
| **xtask** 7,478 | `app_logic` check, after the squash | 571 c | Low |
| | Own HTTP client in `smoke` (422 c) to a crate | 300 e | Low |
| | Contract, route and type checks share one reader | 200 e | Low |
| **extract** | Whole crate (owner agreed; it may sit in the plan's "rest") | 343 c | Apps must give words first |
| **platform** 2,668 | `access.rs`, `convert.rs`, `session.rs` by typed calls | 400 e | Middle |
| **dav** 4,603 | Ranges, conditions and dates shared with `support/content.rs` | 300 e | Middle; real clients |
| **runtime, plugins, api** | Values and `typed.rs` joined; `hidden.rs` once; views gone | 250 e | Low |
| **Sum** | | **about 9,300** | |

That is about 10 % for core, server and dav-sized parts alike, and about 14 % for xtask and platform. `services` adds roughly 4,000 lines to the base.

**A rule must change.** CLAUDE.md says `core` depends on nothing of ours and `api` is the contract. To end the mirroring, the crates should use `api` types directly in `Page<Entry>` and similar. The alternative keeps about 700 lines.

### Only with the owner's word

| What | Lines | What is lost |
|---|---|---|
| Assistant (`ai/*`, its handlers, api types) | 2,174 c | The built-in assistant; MCP stays |
| `xtask ci` | 1,870 c | Local CI; only once Actions run again |
| Technical app page in `/admin/store` (`admin_component_engine`, most of `admin_components`) plus its web part | 550 e | Rollback of a whole generation, single approvals, source trust |
| S3 | 313 c | Storage outside the disk |
| Embeddings and reranking | 400 e | Search by meaning |
| `groupfolders` interface | 242 c | Nextcloud administration of team folders |
| NATS, roles, zones | 200 e | The several-server deployment in `deploy/` |

Together about 5,700, some already in the first table. I recommend two:
- **The technical page.** The new app pages already cover version, permissions and settings. Rollback and source trust must move there first.
- **NATS.** The client is our own and opens a connection per message (`events.rs:169`). Its read loop ends silently when the connection breaks (`:131`), so rights changes could then be missed; I did not check whether subscribers start again. It also cannot join a `Tx`, which `tell` needs.

## 3. What holds memory when idle

| Holder | Expected | Source |
|---|---|---|
| Compiled apps, kept as machine code | The largest unknown; several MB each (e) | `runtime/src/engine.rs`; components up to 8 MiB |
| Bundle cache | 64 bundles in three forms; at 1 MB per set, 64 MB (e) | `bundle_encodings.rs` |
| What the compiler freed but mimalloc keeps | Tens of MB (e) | `main.rs:5` |
| Instance slots | Mostly reserved addresses; resident only where used | 256 stores, 512 memories |
| Connections | A few MB here (e), more inside PostgreSQL | 32 core; 4 per app login, closed after 60 s |
| Rights snapshot | Small for hundreds of people, grows with them | `rights/mod.rs` |
| Threads, TLS, static tables | 5 to 10 MB (e) | |

**Check first how many processes run.** `app.rs:62-86` runs the ticks only in the command host. If deployment starts that beside the web server, both may hold compiled apps, and the 60 MB counts twice.

**Measure** RSS and PSS per process:
1. started without apps;
2. with all apps loaded;
3. after one call to each;
4. after ten idle minutes.

At each point also record memory by region (`smaps`), mimalloc's own statistics, compiled bytes per app, threads and connections.

**Likely cures, in order:**
1. Limit the bundle cache by bytes, or keep only the compressed forms on disk.
2. Return freed memory after compiling.
3. Load compiled code from a file so its pages can be dropped. Whether wash-runtime 2.14 allows this is unchecked.
4. Size the pool for 32 calls, not 256 stores.
5. Lower the core pool from 32 once the pings are gone.

## Order for building at the same time

1. `base` first and alone, with all types and signatures above as compiling stubs.
2. Then `people`, `files`, `search` and `apps` in parallel, each owning its tables.
3. Handlers move per crate; the old function goes in the same change.
4. Before the four rights rules are joined: the two missing tests, app switched off within a request and grant withdrawn within a request.