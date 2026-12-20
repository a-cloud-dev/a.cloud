# a.cloud Design engine

An optional standalone Rust workspace for the a.cloud-native Design UI. It compiles the original
FigCraft `engine`, `format`, `doc` and CPU `render` crates at v0.21.0
(`8484515ecdaaeb1da86e4a452cad52b4d9bd5857`) to WebAssembly. There is no upstream web/egui crate,
HTML app, iframe, WebGL requirement, remote server connection, or second UI to embed.

Initial scope: re-open FigCraft archives, import compatible Figma archives as separate native
copies, traverse page/layer trees, rename and hide/lock layers, create/edit rectangles, undo/redo,
render real PNGs and save FigCraft archives. Complex imported geometry is preserved and rendered
by FigCraft, not recreated with HTML/SVG shapes in React. Imported content and any parser repairs
or warnings remain visible to the caller. This is not a Figma full-fidelity or real-time parity claim.

## Build

Use Rust 1.99, its `wasm32-unknown-unknown` target, and `wasm-bindgen-cli 0.2.129`. Obtain the same
licensed fallback font catalog used by FigCraft v0.21.0:

```sh
git clone https://github.com/storytold/craft-fonts.git /tmp/craft-fonts
git -C /tmp/craft-fonts checkout 24784f1552471dad877558495d2f3acfc50430c5
CRAFT_FONTS_DIR=/tmp/craft-fonts crates/design-engine/build.sh
```

For a memory-constrained build, set `CARGO_BUILD_JOBS=1` and limit the build to two CPU cores
(e.g. `taskset -c 0,1` on Linux).

The output defaults to `crates/design-engine/dist` and contains the worker entry, matching glue and
WASM, and bundled upstream license notices. Feed this directory to the plugin packager as
`FIGCRAFT_ENGINE_DIST`. No generated code is committed to source.

## Worker protocol

Load `design-worker.js` as a module worker. One worker owns one session. Requests are
`{id, op, args?, bytes?}`; responses are `{id, ok:true, result}` or
`{id, ok:false, error, trapped}`. An engine trap requires a fresh worker and reopening the file.

- `open` args `{format:"figcraft"|"fig", name?:string}`, transfers original `bytes:ArrayBuffer`.
- `new`, `snapshot`, `page.select {id}`, `layer.update {id,name?,visible?,locked?}`,
  `rectangle.create {parentId?,name?,x?,y?,width?,height?,fill?}`,
  `rectangle.update {id,name?,x?,y?,width?,height?,rotation?,fill?}`, `undo`, `redo` return
  `{name,pageId,pages,layers,issues,sourceFormat,canUndo,canRedo,createdId?}`.
  Layer IDs are decimal strings; IDs stay stable for native saves. A top-level layer has
  `parentId:null`. Layer geometry contains local coordinates and measured world `bounds`.
- `render` with no arguments fits the page. Explicit `{x,y,width,height,scale}` uses world origin,
  pixel dimensions and pixels per world unit. Output `{x,y,width,height,scale,pixelWidth,pixelHeight,
  mime:"image/png",bytes:ArrayBuffer}` uses world dimensions and transferred PNG bytes.
- `save` returns a transferred FigCraft ZIP `ArrayBuffer`, including for Figma imports. It cannot
  write to Drive itself. The authenticated host owns copy-only routing, permissions and revisions.

Uploaded inputs are limited to 32 MiB, ZIP expansion to 128 MiB, scene editing to 60,000 layers,
and viewports to 4,096 pixels on either edge / 8,388,608 total pixels. The adapter exposes only
explicit operations, not FigCraft's generic command dispatcher. It does not hand Drive credentials
or URLs to the WASM. The worker's resource policy belongs to the host server.

## Optional native live protocol

The trusted a.cloud host owns the authenticated same-origin socket and Drive role. The worker
cannot connect by itself. After selecting a clean native file, send `live.hello` once for a
transferred binary Hello. Submit each received server frame as `live.apply` with transfer-owned
`bytes:ArrayBuffer`. The worker returns:

```ts
{
  state: 'joining' | 'live' | 'fenced';
  snapshot?: DesignSnapshot;
  frames: ArrayBuffer[];
  pending: boolean;
  readOnly: boolean;
  seq?: string; // exact upstream u64, serialized as a decimal string
  notices?: string[];
  peers: { id: number; name: string; color: string;
    cursor?: { pageId: string; x: number; y: number } | null; selection: string[] }[];
}
```

Forward outbound buffers in order. Optimistic live mutations return the same envelope; a new
rectangle retains its `snapshot.createdId` for selection. Send failure, permission change, lease
loss or disconnect must call `live.fence` and start a fresh worker to rejoin, never replay stale
unacknowledged edits into another session. A malformed, oversized, or invalid-order incoming frame
self-fences. `live.presence` accepts optional world `x,y` and up to 32 selected layer IDs; it is
ephemeral. One local edit may be pending; a server transport being open is not an edit ACK.

Ordinary open, new, save, undo and redo are disabled after entering live mode, including on fence.
A separately named **Download copy** may invoke `live.copy` after the worker has opened an
authorized document. A copy can contain unconfirmed local edits and never goes to the Drive
original. The host still owns copy/export permission and the choice to warn before leaving.
The worker checks the server for edit access, caps incoming frames at 16 MiB and outgoing changes
at 2 MiB (presence 4 KiB), and gives each peer FigCraft's own actor-specific ID space.
Figma originals cannot enter this flow; convert them to a separate native copy first.

A gated host must not advertise this protocol when it is only running a local-save worker.
Database persistence, access revocation and WebSocket routing belong to the authority/gateway,
not to this engine crate.

## Verify

```sh
node --test crates/design-engine/tests/worker.mjs
```

The test starts a local HTTP server and a real Chromium worker. Install Playwright and its
Chromium, or provide `PLAYWRIGHT_MODULE` and `E2E_CHROMIUM`. Override the output directory with
`DESIGN_ENGINE_DIST`. Fixtures are synthetic/authorized open-source and documented in
`tests/fixtures/README.md`.


To exercise actual live synchronization, build the private a.cloud FigCraft authority at the
same v0.21.0 pin and set `DESIGN_TEST_AUTHORITY`, then run `node --test
crates/design-engine/tests/live-worker.mjs`. Its browser workers use the real stdio authority
through a fixture relay, including durable checkpoint commit and ACKs; it does not replace
an end-to-end authenticated a.cloud gateway test.
