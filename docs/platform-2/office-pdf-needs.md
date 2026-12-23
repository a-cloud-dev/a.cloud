# What `office` and `pdf` need from the platform

Status: proposal of 2026-12-23. Read from the code and documents, nothing built or measured. It assumes `platform2/round-3` (surfaces, assets, Drive files on pages, picker, file events).

Sizes are estimates of agent time: S under 1 hour, M 1 to 3 hours, L 4 to 10 hours.

## Shape

The engine of each kind of file runs as wasm in a Surface. The component only passes blob ids, checks rights and stores; it never holds a document. So the limits of a component (64 MiB memory, 25 s, 1 MiB per value) stay as they are.

Open, edit and save work with what exists:

1. The page names the Drive entry in `page.files`; the surface gets the bytes with `read(key)`. The handler asks `files.get` for the `version` before the bytes are fetched, so a change in between ends in a conflict, never in a silent overwrite.
2. The surface writes the new file with `upload`, the page code sends a visit, the component calls `files.replace(id, blob, version)`.
3. `conflict` (other version, taken name, lock) is shown by the plugin: reload, or save a copy.

## Needs

| # | Need | Who does it | Size |
| --- | --- | --- | --- |
| 1 | Open with, default app, New menu, icons | host, every plugin | L |
| 2 | Autosave as one running version | host, small change of `files` | S |
| 3 | Core dialogs for a chosen file (share, versions, rename) | host, one component | M |
| 4 | Previews of types the core cannot draw | plugin draws, host stores | M |
| 5 | Fonts | host, every surface | M |
| 6 | Larger uploads for PDF | host, one limit | S |
| 7 | Print and export as PDF | plugin; a test decides about print | S |
| 8 | Several apps in one plugin | host, manifest | M |
| 9 | Working together | host channel, merging in the plugin | L, later |
| 10 | OCR and converters | plugin in the browser first; heavy jobs later | L, later |
| 11 | Certificate signatures | host | L, later |

### 1. Open with

```toml
[[opens]]
extensions = ["docx"]
types = ["application/vnd.openxmlformats-officedocument.wordprocessingml.document"]
path = "/open/{file}"
write = true
icon = "document"

[[creates]]
extension = "docx"
template = "assets/blank.docx"
names = { en = "Document", de = "Dokument" }
```

- Files, Home and search offer the apps that open a type. The choice is `POST /files/{id}/open {app}`: the core gives the grant (with changes only if `write` and the person may write) and redirects to the path. The click of the person is the consent, so there is no second dialog.
- Rights: no new capability, `files` is enough. Only core pages can post there; a plugin page cannot, so an app never grants itself a file.
- Default app: per person and type, else the only installed one, else the one the administrator chose.
- New menu: the core creates the file from the template in the current folder and opens it. The plugin needs no folder grant.
- Grants made by opening are marked, listed under Files in apps, and dropped after 90 days without use. They do not count for file events unless the app subscribes.
- Without a working app the file stays downloadable and shows the generic icon.
- Two servers: rows in PostgreSQL only. Reused: `give_file`, the files-in-apps page, asset reading of the package.

### 2. Autosave

`replace: func(id, content, expected-version, keep: keep)` with `enum keep { version, running }`. `running` replaces the running version of this person (15 minutes), `version` is a checkpoint. Reused: `put_session` and `drafts.rs`, which have no caller today. It matters because a surface has no storage: the server is the only place to recover from a closed tab. Limit: at most one save per 5 s and file.

Locks are not needed for a first version, since `replace` already answers `conflict` for a locked file. `files.lock` comes with need 9.

### 3. Dialogs of the core

`<FileActions node={id} actions={['share', 'versions', 'rename', 'download']} />`. The host draws its own dialogs and checks the choice and the right of the viewer. The plugin learns nothing about shares. Restoring a version reloads the page. Also useful for wiki and projects.

### 4. Previews

`files.set-preview: func(id, picture: string, version: string) -> result<_, error>` with a PNG or JPEG of at most 1 MiB, decoded and re-encoded in the render child. Needs a grant with changes. The core shows it until the version changes. The surface draws it on save.

Files that nobody opened keep their icon. Later, if wanted: the render child takes the picture that many DOCX and PPTX files carry inside. PDF and text have thumbnails already, and the search text of office files is already read by `crates/extract`; neither needs anything.

### 5. Fonts

`surface.font(family, weight, style) -> bytes | null` and `surface.fontList()`. The host serves them like the UI fonts it already hands to a surface.

- The core ships open fonts with the metrics of the usual ones (Carlito, Caladea, Liberation), so pages break where Word breaks them. An administrator can upload licensed fonts.
- Rights: none, the list is the same for everybody and says nothing about people. Limits: 16 MiB per font, 256 MiB per instance.
- Two servers: fonts are blobs. Without this, `office` and `pdf` each ship the same files in their assets.

### 6. Sizes

| What | Today | Proposal |
| --- | --- | --- |
| Open a Drive file in a surface | no extra limit | stays |
| Upload of a surface or page | 64 MiB, 256 MiB waiting | 256 MiB, 512 MiB waiting |
| Asset, all assets, package | 32, 128, 64 MiB | stays; measure the engines first |

64 MiB is enough for office files. Scanned PDFs are often larger. A surface has no threads (no `SharedArrayBuffer` in an opaque origin) and its memory is that of the browser, so engines draw only what is visible.

### 7. Print and export

- Export: the engine makes the PDF, uploads it, the page offers it as `download` or saves it with `files.create` into a folder the person picks. A surface itself cannot download.
- Print: the frame has `allow-modals`, so `window.print()` of the surface should work. Untested in all three engines. If it fails: the surface hands the PDF blob to the host, which prints it (S).
- `render` of the interface list is for rich text and is not built. `office` does not need it.

### 8. Apps in one plugin

`[[apps]] id, names, icon, path` in the manifest: each gets its own entry in the launcher, the New menu and search. One install, one set of rights. Without it, Documents, Sheets and Slides are one entry with a navigation.

### 9. Working together (after the first version)

`surface.join(key)` gives `publish(bytes)`, `onMessage`, `presence`. The core numbers the messages in PostgreSQL, sends them over `NOTIFY`, replays from a number after a lost connection, and checks the right on the file for every connection and again when a choice or share changes. A write from outside ends the channel with `reset`. The core never reads the content. Limits: 64 KiB per message, 30 per second and person, log compacted by a snapshot of the plugin. Template: the parked `editing` module.

### 10. OCR and converters

- First: in the surface (wasm), for the open document. No work for the host. Single-threaded, so long documents go page by page.
- Native programs shipped by plugins: no. A plugin never brings native code.
- If background OCR of many files is wanted: `[[jobs]] class = "heavy"`, approved by an administrator: 1 GiB, 10 minutes, one at a time per instance, claimed with `SKIP LOCKED` so two servers share the queue. The plugin's own wasm component does the work. It needs two things more: reading its own assets (models) and a job that acts for the person who started it, because a job cannot write files today.
- Old formats (`.doc`, `.xls`, `.ppt`): not supported. A converter such as LibreOffice in the child is large and widens what untrusted files reach.

### 11. Signatures

Filling a drawn signature, forms, comments, redaction, passwords and page operations happen in the surface. A certificate signature needs a key the plugin cannot read: `sign.digest(sha256) -> signature, chain` with a key per person kept by the core, only in a visit of that person, confirmed in a core dialog, audited. Checking signatures of others stays in the surface.

A redaction is only safe if the old versions go too: `pdf` saves redacted files as a new file, and says why.

## Not needed

- No office-specific interface, no editor plugin others depend on, no server-side parsing of documents by the core for editing.
- No new interface for comments (they are in the file), templates (assets), or clipboard and input methods (the surface has its own DOM).

## Order

1 and 2 first: with them `office` and `pdf` are usable for one person. Then 5, 3, 7, 6, 4, 8. Then 9. 10 and 11 when asked for.

## Open

- The wasm engines were never built completely for this shape. Their size against the asset limits and their speed without threads should be measured before anything else.
- Whether drawing with 25 MB or more of wasm starts fast enough in Firefox (a surface took 476 ms there when almost empty).
