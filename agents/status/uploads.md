# uploads

Order of 25 December, 21:30, done. b449bd4e merge of main 344266da, 0d55f67f limit, bb88eb65 thumbnails, 34a6ee98 S3 client.

- **Limit:** `S3_COPY_BYTES`, 10 GB if not set, `0` keeps no copy. The copy used longest ago goes first, down to nine tenths. Files in use or on their way can exceed the limit for that time.
- **In use, once, two processes:** file locks from the standard library, no new dependency. The operating system drops the locks of a process that dies. Needs a data folder with working `flock`.
- **Copies lie in `copies/`, no longer in `blobs/`:** `blobs/` may hold the only copy from the time before S3, so it is never tidied. Copies that older versions left in `blobs/` cannot be told apart and stay.
- **Fewer copies:** the assistant, MCP reading and components read the start of a file from S3 without a copy. A thumbnail that exists no longer fetches the original. An empty file in S3 reads as empty, not as an error.
- **`hmac`** moves from the test dependencies to the server: it replaces our own HMAC and is in the lock file already.

Red with the setting in place but without the limit, green now: least recently used, in use and room after release, larger than the limit, two readers, two processes (real binary and a second process on one folder), copy removed by the sweep, existing thumbnail. With the lock taken out, in use, many readers and two processes turn red. Never red on the old code: a reader who leaves, own files stay, many readers, start of a file without a copy.

Lines: S3 client 670 before, 632 now, with a new test of 27 lines; the calendar and HMAC tests are kept, adapted. `copies.rs` is new with 270; blobs and sweep 276 + 127 before, 293 + 141 now. In total more, not less.

Ran in full, PostgreSQL 17, Linux: server 539 on 34a6ee98 (before formatting of one line). On the limit and the new client, before the thumbnail change, which touches only the server: files 5, core 442, dav 195, mcp 13, platform 199, runtime 61, all others: 0 failed. Clippy with all targets and fmt clean. `verify`: 17 passed, only `boundaries` red, as expected. tsc, eslint, vitest 1,514 passed (Node 22, not 24).

**Did not run:** ignored tests (30 server, 2 core, 3 platform, 4 runtime), browser suite, cargo-deny, doc tests, helm rendering. Never tried on a real S3 or MinIO, nor on a network file system.

For the lead: the merge needed an owner for `sign_in_steps`, added to `crates/core/tables.toml` as `identity`.

Question, with what I do if nobody replies: a zip is built whole in `/tmp` before it is sent, and the enterprise compose file gives `/tmp` 256 MB, so larger zips should fail there, with or without S3. I leave it; streaming the zip is a task of its own.
