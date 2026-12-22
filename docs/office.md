# Office: Docs, Sheets, Slides

Started by Codex on 2026-12-16 (crates/office and a local preview), continued in this repository. Whoever works on it reads this file first.

## Principles

1. No data loss. A file is never written back without everything that was in it. What an editor cannot show is kept as an opaque element with its original XML, visible as a placeholder, and written back unchanged. A file that cannot be kept completely opens read-only with the offer to edit a copy. Every save creates a version.
2. The file in Files is the truth. Opening, sharing, permissions, versions, locks and trash are those of a.cloud. No second storage.
3. Parsing of foreign files happens in Rust, in a sandboxed child process with limits on memory, time, unpacked size and number of parts, as `crates/render` does for previews. Never in the web process, never trusted.
4. The editors look and behave like Google Docs, Sheets and Slides. The owner's screenshots are the measure, at the same window size, side by side.
5. One sees what a control does, text is the second hint (owner, 2026-12-16): previews instead of names, an icon on every menu entry, dense menus, tools on the object itself, entries that cannot work right now are absent. The twenty most common tasks need no more steps than in Google Docs or Word, measured in artifacts/design/office/usability.md.
6. The rules of AGENTS.md apply without exception: TypeScript, Material UI and the one theme, Inertia pages, no comments, small files, generated types from `crates/api`, tests.

## Layers

| Layer | Place | Owns |
| --- | --- | --- |
| Formats | `crates/office` | Models of document, workbook and presentation, reading and writing DOCX, XLSX, PPTX with opaque parts. No HTTP, no database |
| Conversion process | `crates/office` binary | Runs the formats on untrusted bytes, with limits |
| Contract | `crates/api` | Model types and routes, generated for TypeScript |
| Storage | `crates/core` | Editing sessions, revisions, saving as a version, permissions |
| Pages and handlers | `server` | `GET /office/{file}` and the JSON routes for saving |
| Editors | `server/resources/js/features/office/{shell,engine,port}` | One shared shell (title, menus, toolbar, share, saved state), three editors, each loaded only when needed |

## Working together at the same time

Not in the first step, but the models are chosen for it: Yjs in the browser, yrs on the server, one shared document per file. Comments and suggestions follow on the same base.

## Order

1. Docs, Sheets and Slides open from Files, save as a version, lose nothing.
2. Look and behaviour level with the screenshots.
3. Breadth: tables, images, lists, headers and footers, more formulas, charts, layouts, themes.
4. Simultaneous editing, comments, suggestions.

## Formats and saving (step 1)

How a file is kept whole: `crates/office` opens the package, maps what the editors understand into the model and keeps the rest.

- Documents: every body block (paragraph, table) is rebuilt from its model and compared with the original XML at import. Only blocks that survive the comparison are editable, all others arrive as `opaqueBlock` with a `ref`, inline things the editor cannot show (fields, bookmarks, drawings, comment anchors) as `opaqueInline`, unknown run properties as `opaqueMark`. The original XML never travels to the browser: a save names refs and the server takes the XML from the revision the save is based on. An unknown ref is a 422 and saves nothing.
- Saving patches the original: blocks whose model did not change are written back as the original bytes, changed blocks are rebuilt from the original block plus the changes, every other part of the package is copied byte for byte (compressed entries are copied raw). Parts that must change (relationships, content types, numbering, media) are patched as text.
- Spreadsheets: rows and columns have ids, cells are addressed by `rowId:colId`; cell, row, column, merge, sheet and style changes patch the original sheet XML row by row, the rest of the sheet (conditional formats, validations, drawings, pivot tables) is untouched. Shared formulas are expanded on open and split cleanly on save. calcChain is dropped when formulas change, Excel rebuilds it.
- Presentations: see `docs/office-presentations.md`.
- IronCalc, umya-spreadsheet and calamine were read and not used for files: IronCalc and umya rebuild the workbook from their own model and drop what they do not model (charts, drawings, pivot tables, conditional formats in part), calamine reads only. IronCalc stays the choice for the calculation engine in the browser.

Where it runs: the conversion binary `acloud-office` is started per request by the server with an empty environment (only `ACLOUD_ALLOW_UNCONFINED` is passed on), limits on CPU time, memory (Linux) and Landlock confinement of files, network and signals (Linux; the child refuses to run where Landlock is missing unless `ACLOUD_ALLOW_UNCONFINED=1` is set, then the server logs a warning), 30 seconds wall time and bounded output. Package limits: 64 MiB file, 4096 parts, 48 MiB per XML part, 512 MiB unpacked, compression ratio 200, XML depth 128, no document type declarations, only the five predefined entities, no part names with `..`, absolute paths, backslashes or colons. External relationships are never followed and stay in the file.

Read-only rules (the editor page says why): viewer, locked by somebody else, document protection enforced in the file, workbook or sheet protection, macros in a file that is not macro-enabled, a file the converter refuses (`cannot_keep`), a file over the editor limits (`too_large`: 48 MiB of model, 1.5 million cells, 100,000 paragraphs, 500 slides). A refused or read-only file is never rewritten, "Make a copy" is always offered.

Versions: autosaves of one person within 15 minutes replace that person's running version, a checkpoint (first change, every 10 minutes, leaving, explicit save) pushes the running state as a new version. The version from before a session is never replaced and neither is somebody else's running version (`crates/core/tests/it/drafts.rs`). Writes by sync clients end the running version.

Not done in step 1: presentations, headers and footers saving beyond what the model allows, comments and suggestions, simultaneous editing, cleanup of cached models of deleted files (`DATA_DIR/office`).

## Document vocabulary (what the editor may read and write)

- Table borders: `table.attrs.borders` and `tableCell.attrs.borders` are `{top, right, bottom, left, insideH, insideV}`, each side `{style, width (pt), color ("#RRGGBB" or "auto")}`. A missing side is no border of its own. Changing a side rewrites only that side, other border details of the file stay.
- Lists: `list.start` is the number the list starts at. An item with `numId: null` starts a new list, consecutive items with `numId: null`, the same `kind` and the same `start` are one list, a different `start` begins another one.
- Images: `image.attrs.wrap` is `inline`, `left`, `right` or `break`, `image.attrs.margin` is `{top, right, bottom, left}` in pt. Images with other wrappings (behind text, in front, tight) stay `opaqueInline`.
- Headers and footers: `DocumentModel.headers` holds `{id, kind, variant, doc}`. Editing `doc` rewrites the part. A header or footer with a new id is created (variant `default`, `first` or `even`; `first` turns on a different first page, `even` turns on even and odd headers). A header missing from the list is detached from the section, its part stays in the file. Only the last section of a document is read and written.
- Page numbers: the inline node `field` with `attrs.field` `PAGE`, `NUMPAGES` or `SECTIONPAGES` and `attrs.text` the shown number. Other fields stay `opaqueInline`.

