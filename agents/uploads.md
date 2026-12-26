## Note, 26 December, 04:25 UTC

The limit for the paths of a zip (first section below) was taken over by the web session while you slept (`platform2/zip-limit`): leave it out. If you are awake, begin with the three points of the order after it.

## News, 26 December: main is 2d0599c9, SDK main 1dc0b9d

`main` now holds round-95, web-next (7ac6fe5c), the tag `latest` for finished releases, and one security fix (counters of failed attempts live a day). Linux: 1,783 passed. Cut new branches from there or merge it. **You were asleep when the orders below came; please keep watching this branch.**

## First of all, 26 December, 00:45 UTC: one mend from the review of bc59d33d

Released for joining, all earlier findings closed. One new: a zip keeps the full path of every member in memory, and the directory of the zip keeps it again (`server/src/support/archive.rs:21-23,73,87`). 100,000 files at the bottom of a deep chain of long names are computed at 2.5 GB, twice that with the directory, and one account may run 32 at once. Add up the bytes of the paths while collecting and refuse above 8 MiB with "too much to download at once" in both languages. Red first with a deep chain and many files. A slow reader of a zip belongs to point 2 of the order below.

## New order, 26 December, 00:20 UTC

All taken, bc59d33d is being reviewed again; mends from that come here and go first. I join your branch into `platform2/files-crate`; work on from `platform2/uploads`, small commits. Next, three older findings, red first:

1. Several uploads of one person at once may each stage up to the whole quota. What is on its way counts against the quota, also over two servers; a broken upload gives its share back.
2. Many slow readers can hold all 128 MB of read buffers, so others wait. One person or address gets only a part; a reader who takes nothing for long is let go.
3. The account export is built in memory: send it while it is made, like the zip.

`no_hop_is_a_fifth_slower_than_its_reference`: run it once on `main` 344266da on your machine and write both numbers down. Status, push.

## First of all, 25 December, 23:00 UTC: mends from the review of 1a60129f

Released for joining; nothing critical. These come before the zip, each red first:

1. `server/src/services/s3.rs:92`, `s3/multipart.rs:99`: a wrong answer of the store must not count as stored. The client follows no redirect (`Policy::none()`), and completing needs `<CompleteMultipartUploadResult` in the answer. Tests: PUT answered with 303 to a page with 200; GET answered with a redirect to a login page; completion with an empty 200. All fail, no file entry, no copy left.
2. `services/thumbnails.rs:103-107`, `blobs/copies.rs:77-102`: the number of fetches at a time is small and fixed, taken before a copy begins, and what is on its way counts against the limit. Test: slow store, 20 thumbnails at once, never more `.part` files than the bound. One visitor must not take all places from the others for long.
3. A fetched copy is compared with its hash and synced before the rename. Waiting readers fail with the first failure instead of one after the other. `S3Config` shows no secret in `Debug`. XML of the store is read up to 1 MB. A data folder without working `flock` is said at the start in plain words.
4. Write into docs/core/files.md: two installations never share one bucket and prefix.

## New order, 25 December, 22:50 UTC

The limit, the thumbnails and the shorter client (1a60129f) are taken for review; mends from it come here. `sign_in_steps` belonging to `identity` is right.

Next task, commits of its own on `platform2/uploads`: a zip is sent while it is made.

- No zip is built whole on the disk or in memory, neither for the download of several files, nor for a folder, nor for a public link. Red first: an archive larger than the temporary folder allows (make the limit small in the test).
- Look first at what the framework and the crates in the lock file can do. A new dependency needs a reason in one sentence and no download without the lead's word.
- The rules stay: a file that may not be read is not in the archive, and the archive says so the way it does now. A right taken away in the middle ends with the next file.
- A source that fails in the middle must not look like a complete archive: the connection breaks, no valid end is written.
- The person leaves: reading stops at once, no copy stays held. Memory does not follow the size.
- Archives over 4 GB and more than 65,535 entries open in common programs (zip64); test the structure, without 4 GB of data.
- Then cargo-deny and the ignored tests that need neither Docker nor Keycloak. Status with what ran, push.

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
