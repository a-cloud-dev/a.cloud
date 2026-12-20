# FigCraft realtime collaboration: transport contract

The single-user FigCraft editor must not advertise collaboration until the tests below pass. Reuse the pinned upstream protocol and authority (FigCraft Collab v2 at `8484515ecdaaeb1da86e4a452cad52b4d9bd5857`), not Yjs or an opaque binary broadcast. FigCraft sends property-level batches; its server assigns the sequence, validates changes and resolves conflicts. The Drive file remains the record users own and share.

## Browser boundary

The native a.cloud design editor owns its DOM and same-origin WebSocket at `/files/{id}/design-live`. The pinned FigCraft WASM is a headless document/command/rendering engine; do not ship the standalone FigCraft UI, its hosted invitations or its site client. The host gives the engine protocol bytes, not browser cookies or workspace credentials. No change to existing third-party iframe sandbox policy is needed.

Validate the browser upgrade's exact Origin against configured app origin and require a current authenticated, bound session. Never grant upgrades to the opaque `null` origin. Do not put credentials in the WebSocket URL. Close the connection on navigation, plugin disable and logout.

The WASM client can derive Hello with `figcraft_collab::Client::hello`, decode the first Welcome into `Client::join`, and pass subsequent decoded frames to `Client::receive` with the engine's `collab::EngineRecompute`. Send its returned acknowledgement and repair frames. For a local document command use `Client::edit` and send its optional Changes. Apply reconciled state to the active editor using `Session::apply_remote`, without replacing the editor’s local UI state. Display permission and pending writes from `Client::access` and `Client::pending`; the native frontend must not show a durable save before the authority confirms it.

## Authority and access

1. Resolve the file with the same Drive access and plugin-editor availability checks used by the single-user route. Reject missing, trashed and directory nodes, unavailable FigCraft registrations, unsupported file type and public-share anonymous sessions initially. Derive a room from the instance/workspace identity, canonical node and current Drive revision; never authenticate by the ID or by an upstream invite.
2. Require bounded upstream Hello as the first frame with a deadline. Use the protocol number but replace client-supplied identity, file and token with server-derived values; use the authenticated user's display name and a controlled colour. Use upstream `Server::join_as` with freshly resolved Drive view/edit access. Drop the client's raw Resume for the first release. Enable catch-up resume only once a resume grant is independently bound to an authenticated login session, room epoch and previously issued peer; a bare upstream peer ID is not a credential. Until then reconnect by joining cleanly and resyncing rather than replaying pending edits silently.
3. Accept binary v2 frames only: Changes, Ack, Ping, Presence and bounds-checked Images when the server supports them. No Admin, Manage, Resolve, publishing, open hosting, public plugin directory, shared branches or library management. Do not allow arbitrary identity-changing signals. Authorize every mutation on the live file using the existing Drive permission path, not cached socket role. Recheck view before forwarding any document-bearing frame and on a revocation tick; disconnect a revoked connection and force rejoin on role change. Apply limits equally to read-only connections.
4. Isolate protocol parsing and native file parsing from the server with the existing sandbox convention, configured archive/decompression budgets and pinned dependencies. Rooms need a maximum session capacity; strictly cap compressed/native input, decompressed representation, frames, changes, queue length and bytes, idle time, peers per file and sessions per user, with slow consumer disconnect. Keep presence ephemeral and separately paced/dropped. Never write it into a durable log.

## Persistence and runtime

Load `.figcraft` from the exact latest accessible Drive revision. Do not persist a user's re-upload separately from the collaborative revision. Stage the upstream journal and commit accepted edits with lease epoch and expected head in PostgreSQL before acknowledging the sender or relaying them. A transaction must revalidate edit access and the target revision; when an edit races with revocation or a plain Drive overwrite, fail closed. If the in-memory authority has already mutated and journal commit fails, fence the entire room, close peers and restore it from persisted state; do not continue on a divergent room.

Initially enable only when exactly one configured collaboration authority can run, with an explicit startup guard; do not rely on reverse-proxy stickiness for correctness. Before supporting replicas, use a per-document leased authority with a fencing generation checked in every durable append and checkpoint. Compact only after a conditional Drive version write and durable snapshot record; do not prune the only recoverable changes. Treat a different Drive revision as a room epoch reset. Startup must recover snapshot plus journal before accepting connections, including duplicate-filled retries. Do not auto-retry an obsolete local edit after an external write.

## Release checks

- Two real browser clients edit concurrently; both converge on the same sequence and document, including disconnect and full resync.
- A viewer cannot mutate with a forged Hello, a forged role or raw Changes, but receives current state. Cross-origin, opaque-origin and unknown-ID sockets are rejected without data.
- Revocation and edit downgrade apply to an already-open socket before subsequent delivery or commit; revoked users cannot reclaim an issued peer by sending Resume.
- Other workspace/node/revision/grant combinations cannot attach. In-flight changes cannot cross a room epoch, even after an outside Drive overwrite.
- Killing the authority after a durable commit but before broadcast preserves the edit and prevents duplicate application. Killing it before commit never produces an ACK.
- Simulated process and PostgreSQL errors do not broadcast success. Oversized, malformed and high-rate payloads respect bounds independent of presence. File import and export use the pinned native reader/writer with archive and output limits.
- A real reverse proxy passes the upgrade on the same origin; the headless engine does not gain access to cookies or arbitrary requests.

## Drive checkpoint primitive

`Files::save_design_node` persists a trusted authority's next snapshot and accepted journal batch in the same PostgreSQL transaction as a conditional Drive blob write. The writer enforces current Office and Drive update access, live native file state, file locks, quota, expected revision, and contiguous sequence. The new Drive revision is the recovery fence. An outside normal Save changes that revision and prevents a later attachment from loading the old stream. The reader also rechecks current view access; do not expose checkpoint bytes to a browser. The stored authority state can contain private server state, and only the server-side actor should decode it.

`conformance/figcraft-collab/durable.rs` exercises the pinned authority's commit boundary without a listener. It withholds all acceptance output until an async commit callback succeeds; an error or cancellation drops the in-memory actor and forces a reload from a durable checkpoint. It does not substitute for session middleware, the runtime's native archive reader/writer, broadcasts, or browser bridge tests. This branch does not enable the WebSocket endpoint.

The private worker is built from the pinned source with
`sh conformance/figcraft-collab/build-native-worker.sh /path/to/figcraft /path/to/acloud-figcraft-authority`.
It has no network listener and reads/writes only the host's pipes. The host must start it under the same process resource/isolation policy as other native editors, cap active child processes, enforce the plugin capability and current Drive/zone/session access, and close idle rooms. Use one privately managed authority per canonical file revision; never accept an arbitrary executable path from a request. Launch remains off until the integrated browser, proxy, persistence and revocation tests pass.
