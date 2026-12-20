# Shared canvas and editor engines

Design uses the same ownership boundary as the Office editors: a.cloud renders the interface, while a separately loaded engine owns the document. Design contributes a trusted `engine` editor using the `acloud-design-engine-v1` capability; the host launches its module worker. The worker does not provide application chrome, navigation, permissions, Drive links, or sharing UI.

## What to share

- `CanvasViewport` owns the visible scene and accessible viewport surface. Keep camera state local, separate from persisted content. Never put app-specific shape records, render formats, or permission objects in this surface.
- `LayersTree` is a keyboard-accessible hierarchical navigator. It takes ids, labels, parent ids, and optional actions, not FigCraft object types. A diagram adapter can map groups and architecture elements to it. A flat tool need not use it.
- `PropertyPanel` supplies section and field layout; the plugin decides which fields exist and validates domain-level values through the engine.
- `RequestWorker` matches bounded asynchronous calls by id and rejects pending operations when a worker terminates. The engine defines each operation and validates its own format; UI adapters validate returned data.
- Share, revisions, dirty-navigation confirmation and authenticated links stay in the host. A browser change does not bypass Drive permission, file locks, or a revision conflict.

## What stays in each adapter

Design owns layer kinds, native `.figcraft`, copy-only `.fig` import, constraints, components, and prototype actions. Keep the original Figma file unchanged. Report import warnings rather than implying an exact conversion.

A future Architecture adapter should own service/store/queue types, connection binding/routing, C4 views and deployment/flow metadata. A visual view can reference stable graph identifiers rather than duplicating nodes. Do not reuse the FigCraft file format for architecture graphs.

Use separate boundaries for ephemeral presence (cursor, selection, viewport) and durable engine changes. The transport and durable Drive checks can be shared once the browser integration is verified; the mutation and merge rules belong to each engine. Offline or reconnecting state must not look like a confirmed save.

## Verification

Run the shared canvas component tests, then the native Design browser test with a built headless engine at `E2E_DESIGN_ENGINE_DIST`. The latter establishes real worker/WASM open, native React editing, revisioned save and reopen against test Drive HTTP. Live collaboration requires its own separate browser-to-authority-to-Drive persistence and revocation tests; a synthetic acknowledgement or in-memory sync is not acceptance.
