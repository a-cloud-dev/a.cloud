# uploads

Done, on 53f6441c of files-crate: 876fd9e2 multipart and sweep, 4c819e3b merge.

- **Over 5 GB:** parts of 64 MB (a parameter), larger ones when 10,000 would not hold the file. No file over 5 GB was sent; tests use small parts against a small S3 server of ours that checks signatures. Never tried on a real S3 or MinIO.
- **Broken uploads:** parts are removed at once when one fails or the person leaves. The hourly sweep aborts what a crash left, after seven days. The key needs `s3:ListBucketMultipartUploads` and `s3:AbortMultipartUpload`.
- **Uploaded again during the sweep:** safe, by test. A second loss found and mended: an upload longer than an hour could lose its object to the sweep. It now claims its content every ten minutes. Both tests seen red with the claim taken out of the new code, not on 4dd42a48.
- **Two tests of a6dd64c5 and 3da33875 could never pass** and are corrected: search asked for file names, the sync client asked a router without WebDAV.

Red on 4dd42a48, green here (tests ported to the old interface): thumbnail, search, AI tool, backup, zip, orphan after the sweep, slow store (140 s against its 120 s limit), silent store (no end after 90 s), refusing store (422 instead of 502), memory.

Memory for 256 MB through the real binary to S3 and back: before 270 MB more up and 274 down, now 13 and 21; the test allows 64. Buffers: 64 KB blocks to S3, 512 KB blocks to disk, 1 MB blocks when joining chunks; writes to disk share 64 MB, reads from disk 128 MB per process. Reads from S3 have no shared limit.

Lines (blobs, uploads, pipeline, transfers, sweep): 1,554 before, 1,360 now. S3 client: 335 before, 670 now. Test store: 66 new. Together 1,889 to 2,096, so more, not less.

Ran on the merge, PostgreSQL 17, Linux: files 5, core 432, dav 193, mcp 12 (all with unit tests), server 500 passed, 0 failed; also base, platform, runtime, plugins, render, extract, sandbox, embed, xtask: 0 failed. Clippy with all targets clean. `verify`: only `boundaries` red. Frontend: tsc, eslint, vitest 1,512 passed (Node 22, not 24).

**Did not run:** 30 ignored server tests (17 need Keycloak, the rest built packages or are measurements), 1 in core, 3 in platform, 4 in runtime; browser suite; cargo-deny; doc tests.

Questions, with what I do if nobody replies:
1. With S3, files fetched for thumbnails, search, zip and backup stay on the local disk until deleted, without a limit. I leave it; it needs a task of its own.
2. A failed part fails the whole upload, the client starts again. I add no retry.
