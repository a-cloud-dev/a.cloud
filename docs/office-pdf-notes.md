# PDF on the pdfcraft engine: what exists and what the adapter needs

Status: stopped by the change of course to one editing architecture (the pdfcraft engine behind `crates/editor`). PDF files open in the browser through the pdfcraft adapter of that architecture (`features/office/engine/adapters/pdf`). This page records the sandboxed server worker built before the change; the viewer tools described under "Not done" are about that worker.

## Built

| Piece | Where | Notes |
| --- | --- | --- |
| Scratch folder confinement | `crates/sandbox` (`confine(&[dirs])`, `enter_with_scratch`) | Landlock allows read and write in the given folders only. Test: `a_scratch_folder_stays_writable_and_nothing_else_does`. |
| Frames | `crates/sandbox/src/frames.rs` | Named byte frames over stdin and stdout. Replaces ad-hoc length prefixes for new workers. |
| Worker main loop | `crates/sandbox/src/worker.rs` (`serve`, `read_limited`, `parse_failure`) | `acloud-office` now uses it (about 40 lines less). |
| Worker pool and cache | `server/src/services/worker.rs` (`Worker`: per-person slots, single flight, sharded cache, sweep, `memo`) | `Office` now uses it; its three cache tests moved here. |
| File save path | `server/src/support/file_save.rs` (`store`, `conflict`) | Extracted from `office_save.rs`; any type writes a new file version with the same revision conflict handling. |
| PDF worker protocol | `crates/pdf` (`Request`, `Step`, `run_job`, allow-list of tools) | The server crate has no pdfcraft code. |
| PDF worker | `crates/pdf/worker` (own workspace, bin `acloud-pdf`) | Runs `pdfcraft-automation` (default features off) in a scratch folder under Landlock, rlimits, 30 s, output cap. Tests: `crates/pdf/tests/worker.rs`. |

## Why a separate workspace

`pdfcraft-sign` pins `rsa =0.10.0-rc.18`, `craft-i18n` pins `icu_normalizer ~2.3`; the main lock has `rsa 0.10.0` (jsonwebtoken) and `icu_normalizer 2.4`. Cargo cannot hold both in one lock. pdfcraft also needs `[patch.crates-io]` (hayro, krilla, lopdf, vello, linesweeper) at craft-libs rev `9888a585` and pdfcraft rev `9744bd9c`, which would replace `hayro 0.10` used by `crates/render`. The worker is built with `cargo build --manifest-path crates/pdf/worker/Cargo.toml --target-dir target`; update with `cargo update --manifest-path ...`. The new editor architecture builds the engine for wasm and native in its own workspace too, so the same constraint applies: one workspace for all engines, outside the main lock, with one craft-libs rev (note: `crates/office` pins craft-libs `78a6d780`, pdfcraft `9888a585`).

## What the adapter needs

- Automation tools (`doc_open`, `page_*`, `comment_add`, `form_fill`, `redact_*`, `doc_protect`, `doc_optimize`, `doc_save`) are a complete command set over JSON; use `Session` and `Edit` of `pdfcraft-engine` directly for `commands()` and undo.
- Rendering: `page_render` (PNG, dpi 1..600) is CPU raster; the wasm view can reuse it or draw tiles.
- Text layout for selection: `text_lines`, `text_find` (rects in top-left points). Quads for highlights are `[x0,y0,x1,y0,x0,y1,x1,y1]` in the same space.
- An encrypted file needs the password at open; `doc_unprotect` then `doc_save` removes it.
- Untrusted bytes: keep opening in the sandbox child for checkpoints; the worker here is the template.

## Verification state

The worker resolved its own lock (`crates/pdf/worker/Cargo.lock`) and compiled most of the dependency graph, but a full build was never completed (disk full, build stopped). `crates/pdf/tests/worker.rs` skips when the binary is missing (fails under `CI`), so the worker code (`engine.rs`, `main.rs`) is unverified. The spike in a scratch crate did prove the tool calls (render, text_lines, comment_add, redact, doc_protect, form_fields, page_*) on generated PDFs.

## Not done

Viewer UI, organize, annotate, forms, redact, protect, optimize, sign and the files-app hook were designed but not wired. `Dockerfile` builds only the main workspace; the worker build line above must be added when this ships (the `deploy/Dockerfile` diff in the tree belongs to another agent).
