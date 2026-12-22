# Editor adapters: notes for the orchestrator

Changes to shared contracts, all additive.

## Spreadsheet (gridcraft)

- `CommandDescriptor.collab` (`'anchored' | 'exclusive' | 'local'`) in `crates/editor/host/src/host.rs` and `engine/types.ts` (optional there). The document adapter fills it from `mutates` (anchored or local). The spreadsheet host classes every command: `local` for what is not undoable (selection, view, queries) and for undo and redo, `exclusive` for structural commands (rows, columns, sheets, sort, remove duplicates), `anchored` for the rest.
- `EditorAdapter.Canvas` (optional): replaces the page viewport in `EditorHost` for engines that draw their own surface. The grid is drawn by the page from `view`; there are no raster tiles.
- `EngineSession.window(query)`: `view` with a query, uncached. The default `view()` keeps its meaning and for a workbook returns the first window with the usual `pages` (one per sheet), `caret` (the active cell in cell units) and `selection` (ranges in cell units), so the format store fingerprint works.
- `engine/loader.ts` loads the wasm module per kind. `KIND=<kind> crates/editor/wasm/build.sh <out>` builds one module per kind. `addFont` exists in the document module only.
- The host feature `spreadsheet` pulls `gridcraft-engine` into the editor workspace (same craft-libs `[patch]` as the engines workspace). Default features of `acloud-editor` are `document` and `spreadsheet`; the wasm crate builds with `default-features = false`.
- The native child `acloud-editor` takes the kind from its arguments for `checkpoint`, `probe` and `convert`, and names the file by kind (`xlsx`).

## Needs a change outside this branch

- `crates/office/src/editor_child.rs::checkpoint_in_child` passes `"document"` to the child. It needs the kind (`document`, `spreadsheet`) from `shared::kind_of(&entry)` in `server/src/routes/editing.rs` and `server/src/services/office.rs`, so spreadsheet checkpoints replay on the original workbook. The child already accepts `checkpoint spreadsheet`.
- CI: the engines job builds `KIND=spreadsheet crates/editor/wasm/build.sh <out>` next to `document`. `server/resources/js/ui/editor/engine/loader.ts` references both modules, so every web build needs both generated directories.
- Command labels in the toolbar, menus and palette come from the engine in English. German labels per command id are in `features/office/engine/adapters/spreadsheet/de.ts` with a coverage test against the real registry; wiring them into the chrome is the editor UI session's call (the chrome does not take a label table yet).
- `view.zoom` on the grid: the grid ignores the page zoom for now (its zoom steps are fixed at 100 %).

## Presentation (deckcraft)

- Host feature `presentation` (`crates/editor/host/src/presentation*.rs`). Slides and shapes have stable numeric ids, so an operation carries `@at` = `{slide, slides, shapes}` (ids) and a replica resolves them in its own document: nothing is mapped, an op on a slide that is gone is a no-op. A command the engine refuses on replay (for example a shape another author deleted) is skipped as a no-op on every replica instead of failing the checkpoint. Classes: `exclusive` for slide delete/move/layout/reset/outline/reuse and the master, section, design, document and handout commands; `local` for what is not undoable; `anchored` for the rest. Table: `docs/editor-collab-classes-presentation.tsv`.
- `view` returns `slides`, `current`, `shapes` (boxes resolved from the layout for placeholders), `selected`, `notes`, and the base `pages` (one per slide, in points). `tile` renders a slide with the engine at the requested scale. Ids travel as numbers, the way the commands take them.
- `addFont` now exists in the document and the presentation module. The loader passes fonts to every kind but spreadsheets.
- The replay route accepts presentations; the engines job builds the `presentation` module and runs the web tests on it.
- Not done for presentations: drawing and resizing shapes with handles, rotating, inserting shapes and pictures from the canvas (the ribbon commands that need parameters stay out of the menus, as in the document editor), animations and transitions UI, slide show.

## PDF (pdfcraft): findings, not built yet

- The engine has no string command registry that a browser host can call. `pdfcraft_engine::Session` holds documents (`open_new(name, Arc<Vec<u8>>) -> DocId`, `save_bytes`, `undo`, `redo`, `get`) and edits go through `session.apply(id, Edit)` with a 127-variant `Edit` enum. `pdfcraft_automation::Automation::call(tool, json)` is the JSON tool surface (the MCP tools, with `tools::find(name)` giving schemas), but it is path based (`doc_open` reads a file under a root), so a browser host needs its own registry over `Edit` or an additive `open_bytes` in automation.
- Edits that a PDF adapter needs and their variants: pages `RotatePages`, `DeletePages`, `MovePages`, `ReversePages`, `InsertBlankPage`, `DuplicatePages`, `InsertPagesFrom`; annotations `AddAnnotation` (an `annot::NewAnnotation { page, shape, style, contents, author }`), `DeleteAnnotation`, `SetAnnotationContents`, `MoveAnnotation`, `ReplyToAnnotation`; forms `SetFieldValue { name, FieldValue }`, `ResetForm`; redaction `ApplyRedactions`, `ClearRedactions`; document `SetInfo`, `Flatten`.
- Rendering: `pdfcraft_render` (`RenderRequest { page, kind, tile, scale, tag, preview }`, `RenderedPage { width, height, rgba (premultiplied), error }`).
- Collaboration classes that follow from the model: annotations and pages are addressed by index (`page`, `index`), so page commands and annotation delete/move/contents are `exclusive` (use the editing lock), adding an annotation, `SetFieldValue` (by field name) and `ApplyRedactions` of marked areas are `anchored`/`exclusive` respectively, and view commands are `local`.
- The repository has no PDF corpus. Test files must be generated (a small hand-written PDF with an AcroForm text field is enough) or taken from a public-licence source with its origin noted.

## Old spreadsheet editor removed (v0.1.0)

Deleted: `server/resources/js/features/office/sheets/` (own SheetStore, calc worker, grid, 22 test files), `server/resources/e2e/office.spec.ts` (old sheet e2e), the `@ironcalc/wasm` dependency, and the `sheets` branch of `OfficeEditorHost` and `OfficePage`. Spreadsheets always open on `EnginePage`; there is no `?legacy`. The editor-ui session must not delete these again; `features/office/shell`, `commands/definitions.ts` and `i18n/*/sheets.ts` stay because the shell still used them.

Behaviours of the old editor with no new test (feature entries dropped from `docs/feature-map.toml`):
clipboard copy/cut/paste as text and html, formula autocomplete and signature help while typing, merge and unmerge, filter with values checklist, conditional formatting, charts, row and column header context menus (insert, delete, hide, show, sort, freeze), custom number format code with preview.
Remapped with partial coverage only: whole row/column selection by header click, Ctrl+D/Ctrl+R, German formula names and separators, sort UI, sheet tab duplicate, hide, colour and reorder UI, number format buttons.
Print of a sheet (see `docs/office-shell.md`) is still open.
