# uploads

Orders of 25 December, 22:50 and 23:00, done. 239084be zip, bc59d33d mends from the review.

- **Zip:** written while it is sent, with `zip` from the lock file and the framework's `Download::try_stream`; no temporary file, no copy, no new dependency. Rights are asked again per file. A failing source breaks the connection without an end. The limit of 2 GB is gone; 5,000 chosen, 100,000 entries in all.
- **Mend 1:** no redirect is followed; joined parts need `<CompleteMultipartUploadResult`. Beyond the order: a stored file needs an `ETag`, a range needs status 206.
- **Mend 2:** four fetches at a time per process, taken before a `.part` is made. A file on its way counts with its full size at once. Thumbnails with S3: two places per person, or per address on public links.
- **Mend 3:** hash compared and synced before the rename; readers in one process share a fetch and its failure, a second process tries once itself; no secret in `Debug` (also `ClusterConfig`); XML up to 1 MB; a data folder without working `flock` is an error line at the start, the server still starts.
- **Mend 4:** in `docs/core/files.md`.

Red on the old code, green now: zip without temporary folder, broken source, person leaves; redirect on PUT, empty completion, wrong content, 20 files at once, waiting readers, secret, long list. Red only with the new code taken out: file on its way counts, one visitor, copy in use without its lock. Green from the start or never seen red: memory of the zip (the old one lay on the disk), right taken away in the middle, copy released when the reader leaves, zip64, `flock` check, first reader leaves. In the same tests, but after the case that failed first, so not seen red by themselves: redirect on GET, sign-in page with 200, range without 206. The sync before the rename has no test.

Zip64: 70,000 entries and the large sizes as tests. Once by hand, not in the suite: 4.6 GB sparse and 70,001 entries, both opened by `unzip` and Python.

Lines in `src`: 607 added, 233 removed. Zip and handler 201 before, 363 now, 51 of them tests; copies 270 before, 427 now; S3 client 632 before, 651 now; thumbnails 178 before, 194 now.

Ran in full on bc59d33d, PostgreSQL 17, Linux: server 557, core 442, files 6, dav 195, mcp 13, platform 199, runtime 61, xtask 190, all others: 0 failed. Clippy with all targets and fmt clean. `verify`: 17 passed, only `boundaries` red, as expected. cargo-deny 0.22.3 (installed outside the repository as in ci.yml): ok.

Ignored tests, one after the other, debug build: 6 server, 2 core, 3 platform, 0 failed. The search benchmark enforces no targets at its default size. `hanging_work_of_one_plugin_does_not_hold_up_another` passes, though its reason says it cannot yet; I left the mark. Runtime in release: 3 passed, **1 red**: `no_hop_is_a_fifth_slower_than_its_reference`, 4 runs of 4 on this cloud machine with 4 cores (small value, repeated hop 0.27 to 0.29, reference 0.22; 100 records 21 to 24, reference 18). This branch changes nothing in `crates/runtime`; I did not run it on main and left the reference alone.

**Did not run:** 17 tests that need Keycloak; 7 that need a package built with the SDK repository, which I do not have; browser suite, frontend checks (no file of the web changed), doc tests, helm. Never a real S3 or MinIO, nor a disk without `flock`.

Questions, with what I do if nobody replies:
- A public link offers no zip of a folder today, so there was nothing to change. I add none.
- The account export (names and dates, no contents) is still built in memory. I leave it.
