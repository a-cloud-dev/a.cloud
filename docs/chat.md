# Chat: Matrix inside a.cloud

Owner decision, 2026-12-16: chat speaks Matrix, as `crates/matrix` on `crates/core`, no separate homeserver. Accounts, groups, blocking, devices, audit, quota and backup are ours; every replica serves any request.

a.cloud is the Matrix server and the MatrixRTC focus. It has no chat or meeting page of its own: people use a Matrix client such as Element. A web interface comes back as a plugin from the store.

Marks in sections 1 to 4: **[V]** read in a source when this was designed, **[A]** assumption or knowledge not re-checked. Sources opened: spec.matrix.org v1.19 client-server API and index, MSC4186 page, crates.io (ruma, str0m, matrix-sdk-crypto), the READMEs of Tuwunel and matrix-sdk-crypto-wasm, a web search on Element X, the installed `laravel-rust` 0.3.0 docs. Synapse and the Ruma sources were not read.

## 1. What the clients need

- **Sliding sync**: Element X implements only simplified sliding sync (MSC4186); the proxy variant is dead [V, search]. MSC4186 is merged [V]; Synapse and Tuwunel serve it natively [V]. Without it Element X does not work at all. Element Web still works with plain `/sync` [A].
- **Sign-in**: the spec v1.19 keeps `m.login.password` and legacy login, and the OAuth 2.0 API (since v1.15, i.e. MSC3861 successor) may be offered instead of or beside it, never mixed in one session [V]. Element X is moving to OAuth-only; the matrix.org material says only that Matrix Authentication Service has a password compatibility layer [V, search]. **I could not verify that today's Element X accepts plain password login. This is risk number one.** Plan: step 0 is a spike with a real phone against a stub. Fallback is a.cloud as its own OIDC provider for the OAuth API (authorization code with PKCE, dynamic client registration, scopes `urn:matrix:client:api:*` and `urn:matrix:client:device:*`) [A]; it fits our sessions and 2FA better anyway, and SSO and second factor come for free.
- **Push**: `pushers/set`, `pushers`, `notifications`, push rules [V]. Element X on the stores can only use Element's own gateway (its APNs/FCM keys are theirs) [A]. What leaves our server: push token, app id, room id, event id and counts with the `event_id_only` format, never text or names [A]. The admin can see this in the audit log and switch push off. Own gateway only for self-built apps.

## 2. Ruma, Laravel Rust, scaling

- **Ruma**: crate `ruma` 0.18.0, licence MIT [V]. Gives all request/response types of the client API (including MSC4186, merged there [V]), events, identifiers, canonical JSON; the workspace also has event signing and state resolution crates (`ruma-signatures`, `ruma-state-res`) [A, not opened]. We write: the whole server side (routes, storage, auth of events against current state, power levels, sync assembly, receipts, push evaluation, key and to-device queues, media, rate limits). Event auth for linear rooms is about 400 lines on top of Ruma types. Tuwunel (Apache-2.0, Rust, RocksDB, single instance [V]) is a reference for behaviour only; its store model does not fit several replicas. Synapse is AGPL [A]: read, never copy.
- **Laravel Rust 0.3.0**: broadcasting is the Pusher protocol towards a Reverb server; the bundled one is for local development and production means managed Laravel Cloud [V]. That cannot serve a self-hosted cloud, and it carries no Matrix. Reverb is not used; clients use the Matrix sync.
- **Long polling over replicas**: one `PgListener` per replica on one channel `chat`; a writer does `pg_notify('chat', '<room_id>:<stream_pos>')` inside the transaction (delivered on commit, payload far below the 8 kB limit [A]). A replica keeps `user -> parked requests` and, on a notice, checks membership of that room in memory and wakes only the members. Nothing else is shared; a lost notice is harmless because every poll ends after 30 s and re-reads from the token. Calculation, not measured [A]:
  - 1,000 clients: about 33 re-polls per second idle, one DB connection for listening, a parked request is some tens of kB, so under 50 MB per replica; wake-ups are cheaper than one SQL per message.
  - 10,000 clients: about 330 re-polls per second idle (each only compares two numbers, no SQL), 0.3 to 0.5 GB of parked requests across replicas; at one message per client per minute that is 170 notices per second. Postgres serialises `NOTIFY` at commit (global lock) [A], this load is fine; a hundred times more is not, then batch per 50 ms. The real cost is the SQL of syncs that wake up: one indexed range read per woken client. No load test with 10,000 clients has been run.

## 3. Data model without federation, not blocking it

- Tables `chat_*` in PostgreSQL: `rooms` (id, version, created), `events` (event_id, room_id, `stream_pos bigserial`, `depth`, type, state_key, sender, `origin_server_ts`, canonical JSON, `prev_event`, `auth_events`, redacted flag), `current_state`, `memberships`, `receipts`, `account_data`, `devices` (a row per a.cloud session of kind chat, token hash), `pushers`, `device_keys`, `one_time_keys`, `fallback_keys`, `to_device`, `cross_signing`, `backup_versions/keys`, `media` (id, file id, owner) and `inbox`-like notice tables where needed.
- **Room version**: the newest stable one the spec recommends at build time (v11 or v12 [A]; v12 changes room id and creator handling, check before writing). Event ids are the reference hash of the event (`$` plus base64url sha256 of the redacted canonical JSON), not random ids, and every event is hashed and signed with a server key from day one, because adding that later changes every id.
- **DAG kept linear**: one `prev_event`, one writer per room at a time (`SELECT ... FOR UPDATE` on the room row inside the send transaction), so several replicas give one total order and `depth = previous + 1`. Auth events are filled as the spec says. Ruma state resolution is not needed while rooms never fork.
- **Federation later adds**: server keys and `/.well-known/matrix/server`, the `/_matrix/federation` API (send, make/send join, state, backfill, event auth, user keys, media), remote users and their profile and key caches, forks of the DAG and real state resolution v2, server ACLs, retries and queues, remote abuse handling. Cost with this model: 4 to 6 months and a permanent moderation load [A]. Not planned.
- **Server name: automatic** (owner, 2026-12-16). a.cloud takes the host of its public URL. It sits in every user id, room id and signature, so it is stored once, with the first room, and not changed. There is no administration page for it.

## 4. Encryption

- **Policy**: direct messages are end-to-end encrypted always; a room's mode is an instance setting per class, without an administration page: group rooms and team-folder rooms are `required`, `allowed` or `forbidden` (default `allowed`). The server enforces it by rejecting `m.room.encryption` or its removal in `forbidden` rooms and by writing it at creation in `required` ones. Matrix cannot turn encryption off again once on [A].
- **What E2EE takes away**: server search in encrypted rooms (clients search their local copy only), retention by content (we can delete ciphertext by age, not by topic), legal export (only ciphertext and metadata: who, when, which room, sizes), previews in push, file content scanning. Metadata stays visible to the server and is audited. Unencrypted messages are in the platform search index, filtered by membership.

## 6. Attacks and abuse: what must hold, tests

All against real PostgreSQL and two server processes where marked (2P).

1. A user outside a room never gets its events, state, members, receipts, media or search hits (sync, search, media, threads; one test per route).
2. Events a sender may not send (wrong power level, forged `sender`, not joined, banned, changed state of someone else, oversized over 64 KiB) are refused with the spec error.
3. Tokens: logout, device delete, password change, account disable, deletion kill sync at once; token replay across users and a stolen sync token of another user fail (2P).
4. Two replicas send into one room at the same moment: strictly linear `depth`, no duplicate `stream_pos`, no lost wake-up (2P).
5. Rate limits for login, send, invite, key claim, key upload, typing, receipts; one-time-key exhaustion falls back to fallback keys and logs; `sendToDevice` size and count capped.
6. Invites only inside the installation, per-user caps, blocked people cannot invite or message; leaving or being blocked ends access to push and keys.
7. Media: only members and permitted file shares read; quota counts; content type sniffing and `nosniff`; no URL preview (no SSRF); thumbnails run in the existing sandboxed renderer.
8. A message may not carry rights: sharing a file through chat grants exactly the chosen role to exactly the room's members, and removing a member removes it.
9. Audit: logins, device changes, room creation, policy changes, admin reads, exports are in the audit trail; push to the gateway contains only ids.
10. The server never trusts `formatted_body`; sanitising it is the client's job.

## 8. Calls: decision

Element X uses MatrixRTC with LiveKit [A]. There is no built-in SFU: a robust one is months of work and would speak its own protocol, so Element X could not join. Calls use an optional LiveKit server behind tokens that a.cloud issues, off by default. Revisit when users ask for a one-binary install.

## 9. Status of step 1 (crates/matrix)

Spike result, 2026-12-16 (read from branch heads, no commit SHAs: element-x-android `develop`, matrix-rust-sdk `main`; element-x-ios not read):

- **Element X still accepts password login without OAuth.** `features/login/impl/.../LoginModePresenter.kt` tries OAuth first, then `supportsPasswordLogin -> LoginMode.PasswordLogin`. `RustHomeServerLoginCompatibilityChecker.kt` accepts a server if it supports OAuth or password. matrix-rust-sdk `bindings/matrix-sdk-ffi/src/client.rs` (`homeserver_login_details`) sets `supports_password_login` from `GET /login` flows containing `m.login.password`; a missing `/auth_metadata` only logs and sets OAuth to false. So the OAuth provider is not needed for the first version; it stays the next step for accounts with a second factor.
- **Sliding sync must be advertised**: the SDK's `DiscoverUnstable` needs `org.matrix.simplified_msc3575: true` in `/versions` `unstable_features`, endpoint `/_matrix/client/unstable/org.matrix.simplified_msc3575/sync`. The old `org.matrix.msc3575.proxy` well-known is no longer used.
- Not verified: whether sign-in fails or only sync fails without the flag; which `/keys/*` endpoints Element X calls after login (it enables backups and cross-signing automatically); iOS.
- Accounts with a second factor cannot use the password on `/login` (refused with the reason). They sign in on the web and exchange a one-time login token (`m.login.token`, `Chat::issue_login_token`, ten minutes at most, single use).

Done and tested: discovery (`versions`, `.well-known/matrix/client` with the RTC focus when calls are configured (section 11), `capabilities`), `login` (password, token), `logout`, `logout/all`, `whoami`, devices (list, get, rename, delete and bulk delete with user-interactive auth by password), rate limits and audit for login and device changes.

Done and tested since (crate `crates/matrix`, mounted by `server` next to `dav` and `mcp`):

- Profile (`profile`, `displayname`, `avatar_url` empty, presence stub), user directory search with blocking applied.
- Rooms in room version 12 (room id is the create event's reference hash, creators have infinite power, no creator in power levels, create event not in `auth_events`), events hashed and signed with the server key from `Chat::signing_key`: `createRoom` (DM with `is_direct`, private groups, spaces, presets, initial state, encryption policy), invite, join, leave, kick, ban, unban, forget, `joined_rooms`, `state`, `state/{type}/{key}` GET and PUT, `members`, `joined_members`. Event auth against current state and power levels, 64 KiB limit, encryption policy.
- `send/{type}/{txn}` (idempotent per device and transaction), `redact`, `messages`, `context`, `event/{id}`. Edits, replies, reactions are plain events.
- `/v3/sync` and MSC4186 sliding sync (`/_matrix/client/unstable/org.matrix.simplified_msc3575/sync`, also `org.matrix.msc4186`): lists with ranges, filters (`is_dm`, `is_invite`, `room_types`), `required_state` with `$ME` and `$LAZY`, room subscriptions, to-device, e2ee, account data, receipts and typing extensions. Long-poll requests park per replica and are woken by `Chat::listen()` through one SQL query per notice that names only the parked users; nothing is read while parked; the poll ends after 30 s.
- Receipts, read markers, typing, account data (global and per room), tags, filters.
- Keys: `keys/upload`, `query`, `claim`, `changes`, `sendToDevice`, `device_signing/upload` (password UIA when replacing), `signatures/upload`, `room_keys/*` (backup versions and sessions).
- Rate limits for login, send, invite, key claim, key upload, typing, receipts, `sendToDevice`, `createRoom`. Audit of logins, logouts, device changes, room creation, membership changes, key uploads.
- Account lifecycle: a disabled or deleted account loses its tokens at once (token lookup joins the user); the scheduled `chat-upkeep` tick (every minute on the scheduler host) posts its leave events and prunes notifications and device list changes.

Known limits: the sliding sync connection state (sticky lists and subscriptions, rooms already sent) lives in memory of one replica; a request on another replica gets `M_UNKNOWN_POS` and the client starts a new connection. Typing is in memory per replica (no cross-replica fan-out yet). Signatures uploaded for cross-signing are stored, not verified by the server. No room aliases or public directory. The server does not search messages for Matrix clients. Chat cannot be switched off by an administrator setting.
- `relations`, `threads` and push rules (section 10), `pushers`, `notifications`.
- Media: `POST /_matrix/media/v3/upload`, `GET /_matrix/client/v1/media/{config,download,thumbnail}`. 100 MiB per file, 2 GiB per account. A file is readable by its uploader and by members who can see an event that references its `mxc://` URI; active types are sent as attachment with a sandbox policy and `nosniff`.
- Push gateway: `chat_push_queue` is filled in the same transaction as the notification. `crates/matrix/src/gateway.rs` claims jobs with `SKIP LOCKED`, posts the `event_id_only` body (ids and the unread count, never text or names), retries 5 times, removes pushkeys the gateway rejects and drops jobs for targets that are not public https. The checked address is pinned, redirects are not followed, answers are capped at 64 KiB. `CHAT_PUSH_ALLOW_LOCAL=true` allows http and loopback for tests only.
- Link previews are not built: a server-side fetch of hostile pages is a larger risk than its value, and encrypted rooms cannot have them.

## 10. Ported from Tuwunel

Source: Tuwunel commit `a5cef0cbd84a516c4cc4275891abbadfd352ee6b`, Apache-2.0 (`LICENSE` and `Cargo.toml`). Attribution is in the top-level `NOTICE`. Tuwunel's handlers sit on its RocksDB service layer, so each port is a rewrite of its behaviour against `cloud.chat`, not a copy of its text; no Rust file was copied verbatim.

| Area | Tuwunel source | What we took | What we changed |
| --- | --- | --- | --- |
| Relations | `src/api/client/relations.rs` | Three routes (all, by `relType`, by `relType` and `eventType`); default limit 30, maximum 100; `recurse` walks 3 levels and the response names `recursion_depth`; `next_batch` only when more follows, `prev_batch` from the first event; unknown or unreadable parent is one 404 | One SQL recursive query in `crates/core/src/chat/relations.rs` over `m.relates_to`, enforcing membership spans; no ignored-user handling and no bundled aggregations yet; tokens are our stream positions |
| Threads | `src/api/client/threads.rs` | Default limit 10, maximum 100; one extra row probes for `next_batch`; `include=participated`; roots carry `unsigned.m.relations.m.thread` with `latest_event`, `count`, `current_user_participated` | Roots ordered by latest reply, computed in SQL; no MSC3856 redacted roots |
| Push rules | `src/service/pusher/mod.rs` (`ruleset`, `get_actions`), `src/api/client/push/pushrules*.rs` | The ruleset is the `m.push_rules` account data event, a user without one gets `Ruleset::server_default`; actions come from ruma's `Ruleset::get_actions` with a room context (joined count, display name, power levels with creators); rule endpoints read, store, delete, enable and set actions; default rules cannot be replaced or deleted | One evaluation per joined member when an event is sent, with one query for all stored rulesets (`crates/matrix/src/push.rs`); the rule endpoints edit the JSON ruleset in `crates/matrix/src/push_rules.rs`; notifications and highlights are stored in `chat_notifications`; no deprecated-rule migration (MSC4210), no pusher delivery yet |
| Sliding sync quirks | `src/api/client/sync/v5.rs`, `v5/rooms.rs` | A request without `pos` ignores its timeout; a retried request with the same `pos` is answered again with the same response; `is_dm` is answered from the user's `m.direct` account data for list filters and room payloads | Replay keeps the last response per connection in memory (`sliding/conn.rs`); connection state is per replica as before |

Not taken from v5: its position reservation, caught-up connections and knock summaries (no knocks here). Not ported and not planned: Tuwunel's service layer, database and federation code.

## 11. Calls: a.cloud is the MatrixRTC focus

There is no separate JWT service and no `MATRIX_RTC_FOCUS_URL`.

- When `LIVEKIT_URL`, `LIVEKIT_API_KEY` and `LIVEKIT_API_SECRET` are set (see `deploy/calls.md`), `/.well-known/matrix/client` announces `org.matrix.msc4143.rtc_foci` with `{ "type": "livekit", "livekit_service_url": "<APP_URL>/livekit" }`. Without calls the key is absent.
- `POST /livekit/sfu/get` (the lk-jwt-service protocol that Element Call uses; `server/src/http/handlers/rtc_focus.rs`) takes `{ room, device_id, openid_token: { access_token } }` and answers `{ url, jwt }`. The OpenID token comes from `POST /_matrix/client/v3/user/{userId}/openid/request_token` (a.cloud issues it, one hour, `chat_openid_tokens`, at most 50 per account) and is checked in our own database, not over federation.
- Only a joined member of the room gets a token; an invitee, an outsider, a wrong or expired OpenID token and a disabled account get 403.
- The LiveKit room is `matrix-` plus the base64url SHA-256 of the Matrix room id, so every member of the room meets in the same LiveKit room. The identity is `@user:server:DEVICE`.
- The token is minted by `support::call_tokens::mint`, with a ten-minute lifetime. Each token is written to the audit trail as `chat.call.token`.
- The route is rate limited (120 a minute) by the framework, answers cross-origin requests through the framework's CORS section (`server/src/config/cors.rs`, only `livekit/*`), and is a 404 while calls are off.
- Not done: the newer `/get_token` shape of MSC4195 with `slot_id`, and `delayed_events` for call membership.
