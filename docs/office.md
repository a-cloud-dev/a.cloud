# Office: Docs, Sheets, Slides

Started by Codex on 2026-12-16 (crates/office and a local preview), continued in this repository. Whoever works on it reads this file first.

## Principles

1. No data loss. A file is never written back without everything that was in it. What an editor cannot show is kept as an opaque element with its original XML, visible as a placeholder, and written back unchanged. A file that cannot be kept completely opens read-only with the offer to edit a copy. Every save creates a version.
2. The file in Files is the truth. Opening, sharing, permissions, versions, locks and trash are those of a.cloud. No second storage.
3. Parsing of foreign files happens in Rust, in a sandboxed child process with limits on memory, time, unpacked size and number of parts, as `crates/render` does for previews. Never in the web process, never trusted.
4. The editors look and behave like Google Docs, Sheets and Slides. The owner's screenshots are the measure, at the same window size, side by side.
5. One sees what a control does, text is the second hint (owner, 2026-12-16): previews instead of names, an icon on every menu entry, dense menus, tools on the object itself, entries that cannot work right now are absent. The twenty most common tasks need no more steps than in Google Docs or Word.
6. The rules of AGENTS.md apply without exception: TypeScript, the components of `ui`, Inertia pages, no comments, small files, generated types from `crates/api`, tests.

## Layers

| Layer | Place | Owns |
| --- | --- | --- |
| Formats | `crates/office` | Models of document, workbook and presentation, reading and writing DOCX, XLSX, PPTX with opaque parts. No HTTP, no database |
| Conversion process | `crates/office` binary | Runs the formats on untrusted bytes, with limits |
| Contract | `crates/api` | Model types and routes, generated for TypeScript |
| Storage | `crates/core` | Editing sessions, revisions, saving as a version, permissions |
| Pages and handlers | `server` | `GET /office/{file}` and the JSON routes for saving |
| Engines | `crates/editor` | The wordcraft, gridcraft, deckcraft and pdfcraft engines behind one interface, built for the browser |
| Editors | `server/resources/js/features/office/{shell,engine,port}` | One shared shell (title, menus, toolbar, share, saved state), an adapter per file type, each loaded only when needed |

## Editing and saving

The browser edits the file itself with the engine of its type (`docs/editing-architecture.md`) and saves the whole file with `PUT /office/{id}/bytes`. The bytes are opened in the sandboxed converter child before a version is stored. A conflicting revision answers 409, a lock 423, a viewer or a protected file 403, a file that is too large 413.

The conversion binary `acloud-office` is started per request with an empty environment, limits on CPU time and memory and Landlock confinement of files, network and signals (Linux; it refuses to run where Landlock is missing unless `ACLOUD_ALLOW_UNCONFINED=1` is set), 30 seconds wall time and bounded output. Package limits (`crates/office/src/limits.rs`): 64 MiB file, 4096 parts, 48 MiB per XML part, 512 MiB unpacked, compression ratio 200, XML depth 128.

Versions: autosaves of one person within 15 minutes replace that person's running version, a checkpoint pushes the running state as a new version. The version from before a session is never replaced and neither is somebody else's running version (`crates/core/tests/it/drafts.rs`). Writes by sync clients end the running version.

The PPTX writer is our own: `deckcraft-pptx` and `craft-pptx` read into a model and write a new package, which drops parts they do not know.
