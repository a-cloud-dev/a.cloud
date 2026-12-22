# a.cloud

A fast, self-hosted cloud that Nextcloud clients can sync with.

| Path | Owns | May depend on |
| --- | --- | --- |
| `crates/core` | Domain, PostgreSQL, blobs, the search index and its outbox worker. No HTTP. | nothing of ours |
| `crates/api` | JSON types and `routes.toml`, the contract between server and web | nothing of ours |
| `crates/dav` | WebDAV under `/remote.php` | `core` |
| `crates/render` | Thumbnails of PDF and text in a sandboxed child process: the renderer binary and the code that runs it | `sandbox` |
| `crates/runtime` | Plugin engine on embedded wasmCloud: one workload per component digest, the broker that binds business imports, limits and leases. No HTTP ingress, no database | nothing of ours |
| `crates/pdf` | The protocol and job runner for PDF tools in a sandboxed child process. No HTTP, no database. | `sandbox` |
| `crates/engines` | The pins of the ArtCraft engines (wordcraft, gridcraft, deckcraft, pdfcraft) and the one craft-libs revision, in a workspace of its own with its own `Cargo.lock`, `[patch]` and `deny.toml`, so the root lock keeps its versions. Docs: `docs/office-crates-spike.md`. | nothing of ours |
| `crates/engines/word` | wasm size and build probe for the wordcraft engine | nothing of ours |
| `crates/engines/grid` | wasm size and build probe for the gridcraft engine | nothing of ours |
| `crates/engines/deck` | wasm size and build probe for the deckcraft engine | nothing of ours |
| `crates/engines/pdf` | wasm size and build probe for the pdfcraft engine | nothing of ours |
| `crates/office` | Models of documents, workbooks and presentations, package-preserving DOCX and XLSX reading and writing, and the converter binary that runs on untrusted files in a sandboxed child process. No HTTP, no database. | `api` (the model types are the contract with the web), `sandbox`, `protocol` |
| `crates/tex-compiler` | Optional isolated TeX Live worker and Unix socket client. No database or HTTP. | nothing of ours |
| `crates/sandbox` | Landlock confinement, resource limits and running a child process with a timeout and an output cap, shared by `render` and `office`. No HTTP, no database. | nothing of ours |
| `crates/editor` | One editing interface for every file type (open, run command, commands, view, undo, save) with one adapter per ArtCraft engine, and in `wasm` its browser build outside the workspace (the bindgen output needs unsafe). No HTTP, no database. | `api`, `sandbox`, `host`, `protocol`, `child` |
| `crates/editor/host` | The native side of the editor interface: the engine adapters and the command surface the sandboxed child and the wasm build share. No HTTP, no database. | `api`, `sandbox`, `protocol` |
| `crates/editor/protocol` | The wire types between the server and the editor child (operations, probe report, the checkpoint input framing). Serde only, no engines. | nothing of ours |
| `crates/editor/child` | The `acloud-editor` binary: replays an operation log on the original file and merges the result into the original package, converts, probes; runs on untrusted files in a sandboxed child process like `acloud-office`. No HTTP, no database. | `host`, `protocol`, `sandbox` |
| `crates/editor/wasm` | The browser build of the editor interface, outside the workspace because the bindgen output needs unsafe. | `host` |
| `crates/pdf/worker` | The PDF worker binary, in a workspace of its own because pdfcraft cannot join the root lock. | `pdf`, `sandbox` |
| `crates/extract` | Plain text from PDF, DOCX, XLSX and PPTX for the search index: the extractor binary that runs on untrusted files in a sandboxed child process and the code that runs it. No HTTP, no database. | `sandbox` |
| `crates/embed` | Text embeddings for the search index: the client for an `embed` service or any OpenAI-compatible endpoint, and with the feature `onnx` the `acloud-embed` service binary that runs a local ONNX model. Speaks HTTP to a configured endpoint only. No SQL. | `core` |
| `crates/mcp` | Model Context Protocol server for agents at `/mcp` | `core` |
| `crates/mail` | The mail protocols: receiving SMTP, submission, IMAP, delivery to other servers. Speaks to hostile input, so limits everywhere. No HTTP, no SQL. | `core` |
| `crates/mail/fuzz` | cargo-fuzz targets for the SMTP and IMAP parsing paths, run on nightly and outside the workspace | `mail` |
| `crates/matrix` | Matrix client-server API under `/_matrix` for chat, on Ruma types | `core` |
| `crates/plugins` | Signed `.acpkg` packages, Ed25519 verification, Wasmtime AOT runtime, HTTP sidecar adapter, capability guard, registry sync | `core`, `api` |
| `server` | The Laravel Rust app: routes, handlers, sessions, OCS | `core`, `api`, `dav`, `embed`, `extract`, `mail`, `matrix`, `mcp`, `office`, `plugins`, `render`, `tex-compiler` |
| `server/resources` | Its frontend: Inertia pages in React, built with Vite | generated types from `api` |
| `xtask` | `cargo xtask verify`: every rule below as a check | nothing of ours |
| `experiments/component-bindings` | Standalone component integration and lifecycle verification | nothing of ours |
| `experiments/embedded-runtime` | Standalone component integration and lifecycle verification | nothing of ours |
| `experiments/embedded-runtime/consumer` | Standalone component integration and lifecycle verification | nothing of ours |
| `experiments/embedded-runtime/frozen-fixture/consumer` | Standalone component integration and lifecycle verification | nothing of ours |
| `experiments/embedded-runtime/frozen-fixture/provider` | Standalone component integration and lifecycle verification | nothing of ours |
| `experiments/embedded-runtime/native-consumer` | Standalone component integration and lifecycle verification | nothing of ours |
| `experiments/embedded-runtime/provider` | Standalone component integration and lifecycle verification | nothing of ours |
| `experiments/laravel-runtime-lifecycle` | Standalone component integration and lifecycle verification | nothing of ours |
| `deploy` | Docker, Traefik | |

Rules are enforced by `cargo xtask verify`, not by this file. If a correction is needed twice, add a check to `xtask`.

- No code comments. Make the code say it, or fix the cause.
- SQL lives only in `crates/core`.
- The frontend is part of the Laravel app. Pages get their data as Inertia props, changes are Inertia visits. No separate single page app, client router or server-state cache.
- The interface is a strict, dense professional tool: 32 px controls, 36 px rows, 14 px base text (13 secondary, 12 labels, titles at most 20/600), a 4 px grid, radii 4 (chips), 6 (controls, cards) and 8 px (menus, dialogs) instead of pills, neutral white and grey surfaces with 1 px dividers instead of tinted fills, colour only as a signal on status, type, priority, labels, avatars and app icons, one accent for actions, focus and selection, no illustrations. Every control is a shadcn/Radix primitive from `ui/` (`ui/shadcn` and the components built on it). Styling only through Tailwind classes on the theme tokens in `server/resources/css/tokens.css`: no arbitrary values (`h-[13px]`, `bg-[#hex]`, `rounded-[…]`) in features, no inline `borderRadius` (ESLint and `cargo xtask verify` check it). Material UI is being phased out: new code does not import it. Page header, padding and width come from `ui/Page`.
- Features use the components of `server/resources/js/ui`. Menus, popovers, dialogs, buttons, fields and pickers exist there once, for every app and editor. Something missing is added there, not built locally.
- Change `crates/api` first when the server and the web need something new.
- Every user-visible feature is listed in `docs/feature-map.toml` with the test that proves it.
- Tests run against a real PostgreSQL from `DATABASE_URL`. No mocks of our own code.
- Never read the owner's personal files (Documents, Downloads, Desktop, Pictures, mail, browser data), also not for tests or measurements. Test data is generated or publicly licensed, with its source noted.
- Work only in the paths you were given. Never delete, move or overwrite files elsewhere: report them instead.

## Framework first

This is a Laravel Rust app. The framework's way is the default for backend and frontend.

1. Before writing code in `server`, read the matching page of the framework docs for the installed version. Never guess an API from Laravel PHP or Axum.
2. If the framework has a feature for it, use it: routing, validation, sessions, auth, CSRF, rate limits, errors, console, ticks, Inertia, Vite, tests.
   Not in the framework? Look for a Laravel Rust package next (crates.io, github.com/teneo-be/awesome-laravel-rust), then for a plain crate, and write it ourselves last. Read the source of young packages before using them, above all for sign-in and security.
3. A bypass needs evidence from the docs or source that the framework cannot do it, and an entry with the reason in the allowlist of `cargo xtask verify`. Without an entry the check fails.
4. Behaviour that Nextcloud clients rely on follows the Nextcloud source and is recorded in `docs/nextcloud-compat.toml`.
