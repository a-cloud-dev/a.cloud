## New order, 25 December, 21:30 UTC

Your work up to 409d5219 is taken for review; `boundaries` red is expected until the lead changes AGENTS.md. A failed part needs no retry.

Next task, as commits of its own on `platform2/uploads`: with S3, files fetched for thumbnails, search, zip and backup must not fill the local disk.

- One total limit in bytes, a setting with a sensible default, least recently used copy removed first.
- A copy in use is never removed. A file larger than the limit goes away right after use. Two readers of the same file fetch it once.
- Tests red first against your small S3 server, also with two processes on one folder.
- No new dependency without a reason in one sentence.
- Then look whether the 670 lines of the S3 client can shrink without losing a test.
- main is 344266da now: merge it. Update your status with what ran, push.

# uploads: blobs and uploads in crates/files

Branch `platform2/uploads` (c51000a4). It stands on `platform2/files-crate` at 4dd42a48. The model is described in `docs/core/files.md` and `agents/core-interfaces.md` (here).

Done, but **nothing of it has been tested**, only compiled:
- a6dd64c5: blobs, uploads, pipeline, transfers and the sweep moved from core into `crates/files`; `hold` and `release` are the only writers of `dead_blobs`; 1,603 to 1,497 lines.
- 3da33875: connect and idle timeouts instead of one limit for the whole transfer, bodies are streamed, a storage that refuses is a server error with a plain sentence in both languages and 5xx for sync clients.
- c51000a4: multipart to S3, begun, may not compile.

1. Make c51000a4 compile and finish multipart: a file over 5 GB can be stored on S3; parts of a broken upload are removed; a test against a store of the test's own (a second implementation of our trait, or a small HTTP server that speaks this part of S3), without 5 GB of data: the size of the parts is a parameter.
2. Run all of it: files, core, dav, mcp, server; the red tests named in a6dd64c5 must be seen red on 4dd42a48 and green here (thumbnail, search, AI tool, backup, zip download, orphan after the sweep, slow store, silent store).
3. Memory does not follow the size of the file: count what is buffered.
4. Prove or disprove by a test: a file uploaded again while the sweep removes the same blob.
5. The S3 client stays in the server: the framework's storage gives no ranges to applications (`Store::read_range` is private to its crate).
6. Clippy with all targets, `cargo xtask verify`. `boundaries` may be red only for the table in `AGENTS.md`, which the lead session enters.
7. `platform2/files-crate` moves on beside you (history, versions, previews). Merge it when its commits are pushed; its author keeps out of blobs, uploads, pipeline, transfers and sweep, you keep out of the rest.

Done: hash, lines before and after, all suites with numbers.
