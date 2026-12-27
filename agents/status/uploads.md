# uploads

Order of 26 December, 00:20, done on top of main d4ea27f6. 5d963cb3 quota, 1447c8fe read buffers, cb1729b3 data export. The limit for the paths of a zip was done by the web session.

- **1, quota:** pieces were already reserved on main (191f63bf); whole files over WebDAV and in the browser were not. They now use the same table, over all servers, and give their share back when they end, break or the server dies (hourly sweep). Migration 1310. Files that declare at most 1 MB are not reserved, to spare small files a transaction. Pieces of unfinished uploads count against whole files too.
- **2, read buffers:** one person, or one address without a login, gets 16 of the 128 MB, also for zips, app files and pictures. When half is out, their next pieces are 64 KB, so paused downloads do not stop the next. Letting go: a reader who took nothing was already cut, but an HTTP/2 client could stay by sending pings. Now less than 1 KB moved within the idle time closes the connection, unless another request on it is being worked on. Content still in S3 without a local copy does not use these buffers and has no share.
- **3, data export:** written while it is sent, 1,000 rows at a time. It counts as a transfer.

Red on the old code, green now: file on its way over two servers, web upload beside an open upload, many slow downloads of one person (116 MB held, others wait), pings and one-byte windows (3 cases), export of 200,000 files (298 MB more memory before, limit of the test 64 MB). Green from the start: paused downloads, contents of the export, pings without a waiting answer. Written with the new code, never seen red: whole files in core (two tests), the share by itself (two tests).

Lines in `src`: quota 131 added, 41 removed; buffers 296 and 43; export 135 and 57.

`no_hop_is_a_fifth_slower_than_its_reference`, this machine, 4 cores: main 344266da 0.27 to 0.31 (small value, repeated) and 23 to 25 (100 records), six runs, all red. Branch 5464d838: 0.27 to 0.29 and 21 to 24, four runs, all red. References 0.22 and 18. So it is not from this branch.

Ran in full on cb1729b3, PostgreSQL 17, Linux, 56 programs: 54 without a failure. **22 tests red, all from this machine:** 19 of `component_http` need `::1`, there is no IPv6 here (green with 127.0.0.2 put in for a trial, not committed); 2 of `language_file` had no built frontend (green after `pnpm build`); 1 of runtime expects `/proc` mounted with noexec. Server suite 592 passed, core 533, dav 209, platform 286, runtime 201, files 8, xtask 212. Clippy with all targets, fmt and `verify` (22 checks) green on the last commit; each commit compiles by itself.

**Did not run:** all ignored tests except the benchmark above, browser suites, checks of the frontend (no file of the web changed), doc tests, helm, cargo-deny (no new package). Never a real S3 or MinIO. The speed of a single download was not measured again.

**Parts a stopped server leaves in `staging/`** (decided by the owner on 27 December): the hourly sweep removes what nobody touched for a day. A file still on its way to S3 is touched with each claim, every ten minutes, so one that takes longer than a day stays. Both tests in `crates/core/tests/it/staging.rs` seen red: the first on the old code, the second with the sweep but without the touch. Ran after this change: core `it` 247, dav 114, files 8, stalled upload 1, 63 of the server suite (files, uploads, archive, sweep, backup, remote), clippy, fmt, `verify`: green. The other programs did not run again.
