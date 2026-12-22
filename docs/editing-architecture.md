# One editing architecture for every file type

Decision of the owner, 2026-12-17. It replaces the per-type editors in `crates/office` and
`server/resources/js/features/office`, and the "evaluate and cherry-pick" approach of
`docs/office-crates-spike.md`.

## Why

The ArtCraft repositories (github.com/storytold, all MIT OR Apache-2.0, no `unsafe`) already have,
per file type, a headless editing engine with a command registry, sessions, undo, layout and
rendering, and they build for wasm32. Their GUI (`ui-egui`) is a separate top layer that we do not
use. We take the engines and write the parts that are ours exactly once: the web shell, the
collaboration pipeline and the storage. A new editable type then means adding one engine adapter,
not a new editor.

| Type | Engine (headless) | Formats through |
| --- | --- | --- |
| Documents | `wordcraft/crates/engine` (+ `layout`, `render`, `docx`, `docbin`, `formats`) | craft-docx, craft-wordmodel, rtf, odt, doc, markdown |
| Workbooks | `gridcraft/crates/engine` (+ `calc`, `formula`, `functions`, `numfmt`, `chart`) | gridcraft-xlsx, craft-xls, craft-ods, craft-csv |
| Presentations | `deckcraft/crates/engine` (+ `model`, `text`, `render`, `anim`) | deckcraft-pptx, deckcraft-ppt |
| PDF | `pdfcraft/crates/engine` (+ `edit`, `annot`, `forms`, `organize`, `redact`, `sign`) | pdfcraft `cos`, `model` |

Not used: every `ui-egui`, `mcp`, `zotero`, `ocr`, `js` and desktop-platform crate.

## Layers

1. **Engines** (upstream, pinned git dependencies). One `rev` per repository and one craft-libs
   `rev` for all of them, unified with `[patch]` when the app repositories pin different ones.
   Recorded in `NOTICE` and `deny.toml` (`allow-git`). Updates come by changing the pins and
   passing the gates below.
2. **`crates/editor`** (ours, thin). One interface for every type:
   `open(bytes, kind) -> Session`, `run(session, command_id, params) -> Change`,
   `commands(session) -> [CommandSpec]` (id, label, shortcut, enabled),
   `view(session, viewport) -> View` (raster tiles plus caret, selection and hit boxes),
   `undo`, `redo`, `save(session, format) -> bytes`. One adapter per engine; nothing else.
   It is built twice:
   - **wasm** (`crates/editor/wasm`, outside the workspace like `crates/numfmt/wasm`, since
     wasm-bindgen needs `unsafe`). The browser opens, edits, lays out and renders.
   - **native** inside the sandboxed `acloud-office` child (`crates/sandbox`). The server uses it
     only to write checkpoints and for conversions.
3. **Web shell** (`server/resources/js/ui/editor`). One `EditorHost` for every type: it loads the
   wasm of the kind lazily, draws `View` on a canvas, puts an input layer on top for caret,
   selection and IME, and builds toolbars, menus and shortcuts from `commands()` with our shadcn
   components. A type does not get its own editor; it gets at most a small panel config.
4. **Collaboration, once for every type.** A change is a command: `{doc, base_seq, command,
   params}`. Core keeps one sequencer per document (an ops table, SQL in `crates/core`). It assigns
   `seq` and fans the ops out over the existing live channel. A client applies remote ops in
   `seq` order and rebases its own pending ones (undo pending, apply remote, reapply pending). The
   engines are deterministic, so every client converges. A pending op that no longer applies is
   dropped with a notice. Presence (carets, selections) uses the same channel.
5. **Storage.** The original file stays the source. Every N ops or after idle time the server
   replays the log in the sandboxed child, writes the file with the engine's package-preserving
   writer, stores a file version and truncates the log. A Nextcloud client syncs the file as
   before.

## Where computation runs

Opening, editing, recalculation, layout and rendering all run in the browser. The browser is the
sandbox for files the user opens there. The server only orders ops, stores them and writes
checkpoints, and parses untrusted bytes only in the sandboxed child. Thumbnails and search
extraction keep their sandboxed binaries until the engines replace them.

## Gates for adoption and for every pin update

- All tests in `crates/office`, `server/tests/office*` and the office e2e suite pass, or are
  replaced by equal tests on the new path.
- Round trip on our corpus: open and save keeps unknown parts (package preservation).
- Collaboration tests: two clients and concurrent ops on every type converge to the same bytes.
- The wasm size per kind is measured and reported. It is loaded lazily, only when the editor
  opens.
- CSP: `script-src` gets `'wasm-unsafe-eval'` and nothing broader.
- `cargo xtask verify`, clippy and the web checks are green.

## Order

1. `crates/editor`, the wasm build, `EditorHost` and the collaboration pipeline, with documents
   as the first type, end to end. Then delete the old document editor.
2. Presentations, then workbooks. IronCalc goes away; German formula input is added in the
   adapter or upstream.
3. PDF editing.
4. Thumbnails and text extraction move onto the engines where that removes code.

Old code of a type is deleted in the same change that switches the type over.

## Collaboration and the editor interface

Status: the collaboration pipeline (sections 1 to 8 below) is built and tested.

One editing architecture serves every file type. The engines (documents, sheets, slides, PDF) are deterministic command interpreters that run in the browser. Collaboration is generic: the server orders opaque commands, stores them, authorizes every request and fans them out. It never interprets a command.

### 1. The model

- An operation is an engine command: `{ doc, base_seq, command, params }`. `doc` is the file id in the path, `command` is a registry id such as `text.insert` (at most 128 characters of `[A-Za-z0-9._:-]`), `params` is JSON the server only measures (256 KiB, depth 64).
- The server assigns a gap-free `seq` per document and epoch and stores the operation in `editing_ops`. Every client applies the operations in `seq` order. Engines are deterministic, so all clients converge on the replay of the log.
- The file stays the source. The log is the tail after the last checkpoint: a client opens `file version + ops after base_seq`.
- Epoch: the version of the file the log applies to. When the file is written outside the log (WebDAV, restore, copy over) its etag no longer equals `base_etag`; the next request or the 15 s tick bumps the epoch, clears the log and tells everyone with `reset`.

### 2. Client protocol (rebase)

`features/collab/rebase.ts` is a pure module over an abstract `EngineHost`:

```ts
type EngineHost = {
  run(command: string, params: unknown, origin?: 'local' | 'remote'): boolean
  undo(): void
  redo(): void
  historyDepth(): number
}
```

- `run` executes one command atomically: it returns false and leaves the state unchanged when the command does not apply. A command that fails locally fails everywhere, which makes failures no-ops for all clients.
- `origin: 'remote'` must not add to the user's undo history. Local runs push exactly one history entry when they change the state; the rebaser compares `historyDepth()` before and after to know which pending commands are applied.
- Local command: run it, keep it as pending with `baseSeq = lastSeq`, send it.
- Remote operation (not ours): undo every applied pending command in reverse, run the remote command, rerun the pending commands in order. Our own operation arriving from the server is an acknowledgement: it leaves the pending list and nothing is run.
- Every `op` event, live and on `since` catch-up, carries `baseSeq`, the head the author saw, exactly as stored in the log. `applyCommitted` needs it to map `@at`. The Hello event's `baseSeq` is the checkpoint base and is a different thing.
- The author of an operation is the editing instance, its CONNECTION id (`you.connection` in Hello, `connection` on the op event and in the log). The editor calls `setAuthor(connection)` and passes `author = event.connection` to `applyCommitted`; the checkpoint replay passes the stored `connection`. Two tabs of one user are two authors, because neither has seen the other's in-flight operations. After a reconnect the client gets a new connection id, calls `setAuthor(newConnection)` before `applyPending` or `applyCommitted` of its own operations, and re-submits its pending operations under the new connection. The server stores the connection the operation was submitted on. A resubmitted `clientOpId` that had already landed keeps its first connection (idempotent retry), so the client recognises its own operations by `userId` and `clientOpId` and applies the acknowledgement with the connection from the event.
- A stream operation with `seq <= lastSeq` is ignored, with a gap it reconnects. Own operations are recognised by `userId` and `clientOpId`, so they also match after a reconnect with a new connection id.
- Property test: 300 random interleavings of 2 to 4 clients with insert, append and trim commands (some of which fail) end in the serial replay of the log on every client.

Undo and redo of already acknowledged operations are the engine's own business (inverse commands); the collaboration layer only guarantees correct handling of pending ones. Open point for the `EditorHost` step.

### 3. Wire protocol

Types in `crates/api/src/editing.rs`, routes in `routes.toml`, generated TypeScript in `types/api.ts`.

| Route | Purpose |
| --- | --- |
| `GET /editing/{id}/stream?revision=` or `?since=&epoch=` | SSE, one `update` event per `CollabEvent`, SSE `id` = op seq. First open sends `revision` (the etag the client loaded): equal to the log base gives the ops after `base_seq`, otherwise `reset(stale)`. A reconnect sends `since` and `epoch`. |
| `POST /editing/{id}/ops` | `SubmitOps { connection, epoch, ops[] }` to `Submitted { epoch, head, acks[] }`. Re-sending the same `clientOpId` returns the existing seq (idempotent retry). |
| `POST /editing/{id}/presence` | `{ connection, focus }`, 204. |
| `PUT /editing/{id}/checkpoint?epoch&upToSeq&revision` | Raw file bytes. See section 6. |

`CollabEvent`: `hello` (epoch, head, baseSeq, permission, you, roster), `op`, `presence`, `left`, `role`, `revoked`, `reset` (external_write, compacted, stale), `snapshot_due`, `throttled`.

Framework facts (laravel-rust 0.3.0 source, answering the open questions of the earlier design): `EventStream` sends custom event ids (`Event::id`), has no way to set `retry`, sends a comment every 15 s and an end event `</stream>` that we switch off with `without_end_event`. The browser `EventSource` cannot change `since` per reconnect, so the client reads the stream with `fetch` and reconnects with its own backoff (0.5 s to 15 s). Nothing depends on `retry` or `Last-Event-ID`; the query string carries the position.

### 4. Server

`crates/core/src/editing/` (all SQL lives there; migration `0960_editing.sql`).

- `docs.rs`: `editing_docs(file_id, epoch, head, base_seq, base_etag, ...)`, `sync` (creates the row, detects external writes lazily by comparing `base_etag` with the node etag, bumps the epoch), the snapshot rule, checkpoint begin, attach, abort and `sweep`.
- `log.rs`: `submit` validates sizes, batch and depth, charges the rate bucket, takes `SELECT ... FOR UPDATE` on the document row (this serialises writers; seq assignment is therefore gap free and unique), inserts, dedupes by `(file, epoch, user, client_op_id)` and sends `pg_notify`. `since` returns the missed operations or `Stale` when the log no longer reaches back that far.
- `hub.rs`: one `PgListener` per replica (started lazily) on channel `editing`, relayed to a `tokio::sync::broadcast`. Payloads are ids only: `o:file:epoch:seq`, `r:file:epoch`, `p:file`, `m`. Signals are wake-ups: a stream always re-reads the database, so lost or lagged notifications cannot lose data (the 15 s tick is the safety net, a listener error sends `Resync`).
- `presence.rs`: `editing_presence` is an UNLOGGED table with a revision sequence. Name, colour (hash of file and user over a palette of twelve) and avatar are set by the server from the user row; the connection id is a server random. Rows expire after 30 s without heartbeat (every 10 s). Focus payloads are capped at 1 KiB, 10 updates per second per user and file.
- `limits.rs`: `Limits` (defaults below) and in-process token buckets per replica.

Handlers: `editing_stream.rs`, `editing_ops.rs`, `editing_checkpoints.rs`; routes in `routes/editing.rs`. A stream is: authorize (404 for strangers), `sync`, `hello` with the roster, catch-up, then a loop over signals, a 15 s tick (authorization, epoch) and a 10 s heartbeat. Closing the stream removes the presence row.

Limits (defaults): params 256 KiB, depth 64, batch 100, 60 operations per second per user and file with a burst of 200 (429 with `Retry-After`), presence 10 per second, 8 streams per user, 64 participants per file, log 50 000 operations or 64 MiB since the last checkpoint (`log_full`, a checkpoint is due), operations before the base are kept 24 h for late reconnects.

### 5. Authorization

- Every request resolves the file through `Files::find`, which applies the existing share, group and team folder rules: no access gives 404, read gives view, update gives edit. Directories and trashed files are 404.
- Viewers can open the stream and send presence but get 403 on operations, even with an open stream.
- Share create, update, delete and leave send `pg_notify('editing', 'm')`; every open stream re-checks at once. The tick re-checks every 15 s regardless (group changes, moves). Downgrade sends `role`, revocation sends `revoked` and ends the stream. Further operations are rejected.
- The roster only contains the participants of the same file. Operations and presence of another file are never delivered because every read is keyed by file id and checked against the requester.
- Public link guests have no editing route today (all editing routes require a session), so there is no guest presence yet. When link editing is added, guests join as view only with an anonymous label.
- Payloads are never logged.

### 6. Checkpoints

The server only coordinates; the replay that produces a file happens later in the sandboxed child (`crates/editor`) and goes through the existing file save path.

- Rule (`snapshot_due`): `head > base_seq` and either 200 operations since the base or 30 s idle. The stream sends `snapshot_due { upToSeq }` to one editor connection (the author of the last operation, else the first editor in the roster).
- `PUT /editing/{id}/checkpoint` with the produced bytes: checks UPDATE, the revision against the node etag, claims the document (`begin_checkpoint`, 60 s window during which the version it writes is not mistaken for an external write), stores the bytes with `file_save::store` (the same path as `office_save`: quota, locks, version window, `is_checkpoint`), then `attach_checkpoint` moves `base_seq` and `base_etag` and trims old operations. A failed store aborts the claim.

### 7. Web

- `ui/PresenceStack.tsx`, `ui/editor/collab/`: avatar stack with participant colour rings (runtime data, the one allowed colour use), remote caret and selection overlays that take boxes from the engine view, status chip, view-only banner, revoked state and the reset dialog (same copy as the save conflict dialog). They take their strings as props because `ui/` imports nothing above it.
- `features/collab/`: `Rebaser`, `CollabClient` (outbox with one request in flight, ack through the stream, reconnect with `since`, offline queue, role and reset handling), `useCollab` (a plain `useSyncExternalStore`), `CollabChrome` (strings and the components above). `http/collabStream.ts` holds the `fetch` reader and the checkpoint upload, `http/collabSse.ts` the parser.
- States: connecting, live, offline (changes kept, count shown, reconnect now), view (banner with save as copy), revoked, reset.

### 8. Tests and measurements

- Core (real PostgreSQL): `crates/core/tests/it/editing.rs` and `editing_more.rs`: unique ordered seqs under 50 concurrent submits, convergence on the server order, viewer and stranger, revocation signal, idempotent retries and catch-up, epoch reset on external write, limits, checkpoint, presence, two replicas (two `Editing` instances with their own listeners on one database).
- Server (real binary): `server/tests/editing.rs`, `editing/more.rs`: two editors through the stream, strangers on every route, revoked share, downgrade, reconnect with `since`, 413, 422, 429, checkpoint.
- Web: `rebase.test.ts` (property), `client.test.ts`, `collabSse.test.ts`.
- Throughput (debug build, one file, local PostgreSQL, `measure_sequenced_ops_per_second`): about 250 operations per second for a single sequential client, 360 for eight clients with one operation per request and 2000 for eight clients with batches of 20. The per-file row lock serialises writers, which is the intended ceiling per document.

### 9. Decisions and open points

- Operations are never rejected for a stale `base_seq`; only a `base_seq` beyond the head is. The total order plus client rebase gives convergence.
- Rate limits and stream counts are per replica (in memory). Presence, the log and the signals are shared through PostgreSQL.
- The log is not persisted on the client: a reload while offline loses unsent commands. A durable outbox (IndexedDB) is a follow-up.
- Not wired yet: the replay in `crates/editor`, checkpoint scheduling on the server, and `EditorHost` calling `useCollab`.

### 10. The editor interface and the document engine (spike, measured)

Source of truth for the interface: `docs/editor-session-interface.md`. Code: `crates/editor/host` (Rust interface and adapters), `crates/editor/wasm` (browser build), `server/resources/js/ui/editor/` (TypeScript session, canvas host, toolbar generated from `commands()`), `server/resources/js/features/office/engine/` (the document editor page), `PUT /office/{id}/bytes` (save).

#### The interface

```rust
pub trait Editor {
    fn kind(&self) -> &'static str;
    fn run(&mut self, id: &str, params: Value) -> Result<Outcome, EditorError>;
    fn commands(&self) -> Vec<CommandDescriptor>;      // label, location, shortcut, enabled, replayable, local_only
    fn view(&mut self, query: &Value) -> Result<Value, EditorError>;   // pages, caret, selection boxes
    fn tile(&mut self, query: &Value) -> Result<Raster, EditorError>;  // RGBA pixels of a page region
    fn state(&self) -> Value;
    fn save(&mut self, format: &str) -> Result<Vec<u8>, EditorError>;
    fn undo(&mut self) -> Result<Outcome, EditorError>;
    fn redo(&mut self) -> Result<Outcome, EditorError>;
    fn revision(&self) -> u64;
}
pub fn open(kind: Kind, name: &str, bytes: &[u8]) -> Result<Box<dyn Editor>, EditorError>;
```

One adapter per engine (`document.rs` for wordcraft is done; deckcraft, gridcraft, pdfcraft follow as `presentation.rs`, `spreadsheet.rs`, `pdf.rs` behind Cargo features, so each wasm build contains one engine). `view` and `tile` are engine specific JSON and pixels: documents return pages, caret and selection rectangles; a grid would return a window of cells and a slide editor a slide. The TypeScript side (`EngineSession`) is the same for every kind and satisfies `features/collab` `EngineHost` (`run`, `undo`, `redo`, `historyDepth`). The host policy (`policy.rs`) refuses file, macro, script, window and path commands before they reach the engine.

#### Measured (wordcraft rev 0d2bc69, Chromium and Node 22, debug server on localhost)

| Item | Result |
| --- | --- |
| wasm size, `opt-level=s`, LTO, panic=abort, names stripped | 27.6 MB raw, 10.6 MB gzip, 6.9 MB brotli (33.3 MB with names). Code 19.8 MB, data 7.8 MB. No `wasm-opt` was available here; binaryen `-Oz` normally saves 10 to 20 percent. The IronCalc module the sheet editor uses is 2.1 MB raw, 0.73 MB gzip. |
| Cold start, `/office/3`, 33 pages, 21k words | 4.0 s from navigation to editable (download, compile, fonts, open, first layout); 2.2 s on reload with the module cached |
| Node: read + instantiate the module | 44 ms + 122 ms; eight font faces 39 ms |
| Open, 1 page corpus document | 103 to 114 ms, first layout 117 to 131 ms |
| 53 pages | insert 480 paragraphs 58 ms; full relayout 520 ms; one typed character: command 0.3 to 0.7 ms, relayout 130 to 220 ms; caret move 0.2 ms; page tile 137 to 151 ms; bold on everything 358 ms; save docx 110 ms; reopen 109 ms; resident 263 MB |
| 259 pages | full relayout 3.9 s; one typed character 370 to 530 ms; bold on everything 5.0 s; save 229 ms; resident 440 MB |
| Browser, 33 pages | 42 keystrokes including repaint: 74 ms per key (Playwright overhead included) |

The upstream claim of 1.4 ms incremental relayout on 188 pages is not reproduced in wasm: one typed character costs 130 to 220 ms on 53 pages. Native speed was not measured (disk). Typing is usable on the documents we measured; a 250 page document is not comfortable. Options if it matters: relayout only the changed section (upstream), run the engine in a worker so input never blocks (the interface is already message shaped), or lower the page tile cost with partial tiles.

#### Fidelity over the corpus (`crates/office/tests/corpus/docx`, 26 files)

Open, save as docx, reopen, compare:

- Text of `word/document.xml`: identical in 26 of 26. Media parts: identical count in 26 of 26.
- The engine's own render of the original and of the saved file differ in 0.000 percent of the pixels of the first six pages of every file (including the 33 page file).
- Lost parts: `word/printerSettings/*.bin` (5 files, one document). Added parts: `commentsExtended.xml`, `commentsIds.xml`, `commentsExtensible.xml` (modern comments).
- Rewritten, not preserved: the theme part (the format scheme with gradients, shadows and 3D settings is replaced by a simpler one in 24 of 26 files; about 2,000 elements), `w:rsid*` and `w14:paraId`/`w14:textId` attributes, `w:rsid` in styles, some `w:tblInd` and `w:unhideWhenUsed` in styles, and 3,237 `w:rPr` elements in four files (the render is identical, the cause is not analysed, probably empty or redundant run properties).
- Not tested: documents with VBA, custom XML, content controls bound to custom XML, embedded OLE, SmartArt, charts; Strict OOXML; other applications' rendering of the output.

Risk: the engine writes a fresh package, so anything it does not model is lost or normalised (the loss list above is the measured part). Mitigation, decided here: the file stays package preserving on the server. A checkpoint merges the engine output into the ORIGINAL package in the sandboxed child: parts the engine models (document, styles, numbering, comments, headers, footers, footnotes, settings, media it references) are taken from the engine output; every other part (theme, printer settings, custom XML, VBA, `docProps/custom.xml`, unknown relationships and their targets) is copied from the original, with `[Content_Types].xml` and the relationship files reconciled. The merge is new code in `crates/office` (about 600 lines estimated) and needs the same corpus gate as above plus a comparison of the untouched parts byte for byte. Until it exists the browser engine must not write files that contain parts outside the measured set; the server already lists them in `kept` and can refuse the save (`cannot_keep`).

#### Security

- Browser: the untrusted file is parsed by the engine inside the wasm sandbox (no file system, no network, memory limited by the tab). The engine reader limits (256 MiB per part, 512 MiB total, 20,000 entries) are too large for wasm32; the host adds a 96 MiB file limit and clamps tiles. A panic is not caught in wasm (`panic=abort`, no unwinding on `wasm32-unknown-unknown`): the instance traps and is unusable. `EngineSession.recover()` re-instantiates the module, reopens the original bytes and replays the local log; it is written, not yet tested against a real trap.
- Server: never trusts the bytes. `PUT /office/{id}/bytes` writes them to a temporary file, opens them in the sandboxed `acloud-office` child (Landlock, rlimits, timeout, output cap), refuses anything the child rejects (422 `unreadable_file`), checks permission, lock and the revision (409) and only then stores a version through `file_save::store`. A stranger gets 404.
- Commands: the host refuses `file.*`, `macro.*`, `automate.*`, `python.*` and path or URL parameters. Macros inside a file are not run.
- CSP: only `'wasm-unsafe-eval'` is needed for script-src (already present in `csp.rs`).

#### Collaboration fit

- `commands()` carries `replayable` (the engine's `mutates`) and `localOnly`. 120 of the registry's commands change the document; caret, selection and view commands are local and never become operations.
- Determinism: the same commands on the same bytes give the same document (test `the_same_commands_on_the_same_file_give_the_same_document`: two runs, saved and reopened, same text and formatting). Commands read the selection and the active story, so an operation must carry its selection: submit `caret.set` or `select.*` with the operation or make the operation self contained (position parameters). That is the main design rule for the editor host.
- Two blockers in the engine for `features/collab` (see `docs/editor-session-interface.md`): consecutive typing joins into one history entry (measured: five `text.insert` calls, `undoDepth` +1), and there is no way to run a command without adding to the user's undo history. Both need a small upstream change (a flag on `Session::run`); until then the rebaser's "undo once per pending command" is wrong for typing.
- Not replayable as they are: clipboard commands (`edit.paste` reads the system clipboard), time and user dependent commands (date fields, comment authors use `prefs.author`), spelling dictionaries, anything that uses `getrandom`. The list per command is `commands()` (`replayable` is necessary, not sufficient); a per command audit is part of the document gate.

#### Go or no go

| Piece | Verdict |
| --- | --- |
| Interface and adapter pattern (`crates/editor`) | go, built and tested for documents |
| wordcraft engine in the browser for rendering and editing | go for correctness and fidelity; size (7 MB brotli, lazy per kind) and relayout time on large documents are the costs |
| Saving the engine's package directly | no go until the merge save exists; go for new files and for files whose parts are all in the measured set |
| Collaboration on the engine's commands | go after the two engine changes above |
| Replacing the old document editor | after: merge save, the two engine changes, input layer (IME, composition, clipboard, accessibility) finished, one more corpus pass with Word and LibreOffice rendering |

#### Size plan

wasm loaded per kind, only when an editor of that kind opens; content hashed names, long immutable cache, brotli; `wasm-opt -Oz` in CI when binaryen is installed; a size budget file that fails CI only on more than 10 percent growth; fonts (Carlito, Liberation) from our own origin, loaded on demand. Sizes reported by the engines workspace: wordcraft 31.8 MB raw, 10.2 MB gzip, 6.7 MB brotli (without name section: 27.6 / 10.6 / 6.9 here), gridcraft 11.3 / 3.7 / 2.6, deckcraft 15.6 / 4.8 / 3.4, pdfcraft 23.0 / 7.5 / 5.5.

#### Migration of the old document editor

Done in the frontend: `features/office/docs/**` is gone, the parts Wiki and Projects need live in `ui/RichText`. Still to delete: `crates/office/src/docx` read/write for the editor path (the converter keeps what thumbnails, extraction and conversion need until the child uses the engine), the `OfficeModel::Document` JSON, `PUT/PATCH /office/{id}` for documents and the `opaqueBlock` references. Order: merge save, engine changes, host input layer, switch behind a setting, then delete. Line counts are measured when the switch happens.

### Anchored operations (built, document engine)

Wordcraft commands act on the engine's selection, whose positions are `[block, row, cell, block, ...]` paths plus a byte offset. They are not stable under concurrent edits, so an operation in the log carries the author's selection and the replica maps it.

- **Authoring:** `Session.anchoredParams(params)` returns the params with the author's selection in the reserved key `@at` (`{ anchor: Pos, focus: Pos }`). The client submits those params to the sequencer unchanged; the server never reads them. Caret and selection commands are `localOnly` and are never submitted.
- **Applying:** `Session.applyCommitted({ seq, baseSeq, author, command, params })` is how every replica (browser, checkpoint child) applies an operation in log order. It takes `@at`, maps it through the effects of the operations already applied with `baseSeq < seq' < seq` by other authors, sets the selection, runs the command and records the command's effect. A replica's own caret is mapped through the effect of an operation by another author (`setAuthor` names the local user).
- **Effects are measured, not declared.** After each command the adapter diffs the body blocks before and after (`crates/editor/host/src/diff.rs`): a text edit inside one paragraph, a paragraph split, a merge, a splice of blocks or of table rows, or an edit inside one table cell (recursively). Positions then move through the effect (`anchor.rs`): same-offset insertions keep commit order (the later operation lands after the earlier text), a position inside deleted text collapses to the start of the deletion, a position after an edit shifts by its delta, rows and blocks shift their index. Identical neighbouring rows or paragraphs make a diff ambiguous, so the command name and the author's caret break the tie (`insertRowBelow`, `newParagraph` insert after the caret's row or block).
- **Determinism:** every replica runs the same function on the same ordered log, so replicas converge by construction; the tests also check the saved bytes.
- **Tests** (`crates/editor/host/tests/collab.rs`, real engine, two replicas each, both commit orders where the order matters): same-offset inserts give `XY` or `YX` by commit order; a range delete and typing inside it converge, with the typed text surviving or going with the range depending on the order; a table row insert and an edit in a cell below it converge and the edit follows its row; a new paragraph before an edit shifts the edit with its paragraph. All end in identical bytes.
- **Not anchored (documented limits):**
  - Operations in headers, footers, footnotes and text boxes (`Pos.story` is not the body): positions are not mapped.
  - Column insert and delete, and any change that touches several rows of a table in one command: the effect is `Unknown` and positions in that table are not mapped.
  - Commands that move or reorder blocks (cut and paste of whole blocks, sort, move paragraph up and down): they show as a splice and positions inside the moved blocks collapse to the splice start.
  - Commands that read the clipboard, the date or the author (`edit.paste`, date fields, comments, review commands): not replayable, because their result depends on the machine.
  - The author's own earlier unacknowledged operations are not in the mapping frame: if a replica applies `[Y, P1, X]` where the author of P1 and X had not seen Y, X is mapped through Y only. This is exact when the author has at most one operation in flight, and approximate otherwise.
  - A text edit that is also a format change in the same command maps by the text only.

### Optimistic local operations (built, document engine)

The author's own typing is applied as a pending operation on top of the committed state. A committed operation first rewinds all pending operations (document and selection restored from one snapshot, undo and redo cleared), applies the committed operation, then re-applies the pending ones, so the local document is always committed state plus pending edits in send order. Tests in `crates/editor/host/tests/collab.rs`: one pending edit with a concurrent commit ends byte-identical to a replica that applied the committed log; three pending edits rewound and re-applied twice end identical; a rewind with nothing pending changes nothing. Cost: the snapshot clones the block list (shared blocks), and the rewind forces a relayout from `dirtyFromPage`.

### Known limit in v0.1.0: undo is cleared by remote operations

A committed operation from another author (and the author's own acknowledgement) goes through `applyCommitted` or `runRemote` and clears the local undo and redo history of the engine. In a shared document undo therefore only reaches back to the last remote change; typing alone is unaffected. The selective-undo plan below (inverses of the author's own operations, mapped like anchors and submitted as new operations) is not built and is not part of the release.

### Selective undo for collaboration (plan, not built)

Today (v1) `runRemote` clears the local undo stack, so Undo reaches back to the last remote operation. The real fix uses the anchored operation machinery:

1. Every local operation records its inverse when it runs: the adapter already diffs the body before and after, so the inverse of a text edit is a `text.insert` or delete of the exact removed text at the mapped position, of a row insert a row delete, of a split a merge. Formatting commands record the previous properties of the range they changed.
2. The user's undo stack is a list of those inverses, not engine snapshots. In collaboration mode the engine's own undo is never used.
3. Undo submits the newest inverse, mapped through every operation applied after the original one (the same `through_concurrent` mapping, with `baseSeq` set to the original operation's `seq`), as a NEW operation. Other people's edits stay; only the user's own change is reverted. An inverse whose target text has been deleted by someone else becomes a no-op (reported as "nothing to undo there").
4. Redo is the inverse of the inverse, recorded the same way when the undo operation is applied.
5. Commands whose effect is `Unknown` get no inverse; they close the user's undo stack at that point, as `runRemote` does today for everything.

Build order: record effects and inverses for text insert, delete, split and merge; then rows; then formatting ranges; keep clear-on-remote as the default until the three pass the convergence tests with undo interleaved.

### Known limit: long documents

Relayout after one typed character is linear in the number of pages (the layout is paragraph-cached, but placement and the display lists are rebuilt for every page). Measured in wasm under Node with ordinary Normal paragraphs: 24 pages 10 to 18 ms, 115 pages 45 to 60 ms, 259 pages about 115 ms (extrapolated). Documents made of Heading 1 paragraphs are much worse (keep-with-next makes every paragraph look at its neighbour: 290 pages cost 300 to 570 ms). Hot spots in a typical document: `StyleSheet::resolve_para_in` 25 percent, shaping in `layout_para` 33 percent, `ParaProps` clone and overlay 10 percent. No vendoring is planned; the engine runs in a Worker so the page stays responsive, and this is revisited after the foundation.

### The editor child and the replay checkpoint (built, documents)

- `crates/editor/child` builds the `acloud-editor` binary in the editor workspace. Like `acloud-office` it runs through `acloud_sandbox::serve` (Landlock, 25 s CPU, 3 GiB address space) and is spawned by `acloud_office::checkpoint_in_child` with the same 30 s timeout and 160 MiB output cap (`acloud_sandbox::{child_program, run}`). The binary is found through `EDITOR_BINARY` or next to the server binary. Commands: `checkpoint document` (stdin: 8-byte length, the operation log as JSON, then the original file), `convert <kind> <format>`, `probe <kind>`. Wire types are in `crates/editor/protocol` (serde only, no engines).
- `POST /editing/{id}/checkpoint/replay?epoch=&upToSeq=&revision=` (no body) replaces the client upload for documents: the server checks edit rights and the revision, claims the checkpoint window, reads the log with `since`, runs the child on the original blob, stores the returned bytes with `file_save::store` and attaches the checkpoint. The child never touches the database. The child replays with `applyCommitted` and returns `merge_package(original, engine output)`, so unknown parts survive.
- Tests (`server/tests/editing/replay.rs`, real PostgreSQL and the real child): two clients type at the same offset, the replayed file keeps every part name of the original, the second operation lands after the first, the old revision is a 409, a viewer gets 403, a stranger 404.
- Operational note: the child is built by `cargo build --manifest-path crates/editor/Cargo.toml --bin acloud-editor` (the editor workspace has its own lock); the Docker image must copy it next to the server binary, or set `EDITOR_BINARY`.

### Tracked changes and whole-document selections

Under track changes the engine does not remove deleted text: a deletion, including select-all followed by Backspace, only marks the text as deleted (it stays in the paragraph text and is drawn struck through), and `changed` is true. The UI session saw "nothing happens" because the page looks the same apart from the strike-through. This is not a bug; it is the behaviour tests record (`tracked_changes_replay_to_identical_bytes_and_select_all_delete_is_measured`: two replicas replay a delete, an insert and a tracked change to identical bytes). Anchoring is by the paragraph text, which does not change under tracking, so positions stay valid; an edit that removes text outside tracking (a user with tracking off) maps as described above.
