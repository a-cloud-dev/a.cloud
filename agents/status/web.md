# web: files in S3 made complete, points 1 to 3 done, points 4 to 6 wait for 0.7

Branch `platform2/s3-complete`, cut from e7921aff. Code at d5054b86, feature map at 671cf4cd.

**1 to 3, a whole server against the stand-in for S3** (`server/tests/s3_whole.rs`)
- **Green from the start, nothing mended:** search in text and documents, previews, zip. This branch already read them through the store; I had seen those faults on `release-docs`. Restore into another bucket also worked at once.
- **Seen red, now green:** a backup left every file a second time in `copies/` (1,048,576 bytes, now 0). The index fetched a whole long text (8,388,608 bytes on the disk), now it reads only the beginning, from the store.
- **Ran:** server and all crates 1,779 passed, 0 failed, 39 ignored; fmt and clippy clean; verify 17 of 18, `boundaries` red with 15 violations as before this work.
- **Did not run:** any real S3 or MinIO, never tried; the web unit tests and the browser suites on this branch, no file of the web changed.

**The Firefox tab lost in a message flood: the browser alone, left as it is.** Our page counts to 200, closes the channel, removes the frame and keeps nothing. Firefox queues what the page has not taken yet and dies with "out of memory, no more mappings available". The test failed 6 of 60. A bare page without our code: 0 of 72 lost, with a pause of 300 ms in the page 8 of 8.

**Points 4 to 6, design**
- `loose_pieces(piece, since)`: every object that has no hash and belongs to no upload. `open_uploads(person, name, changed_at)` and `upload_pieces(person, upload, chunk, piece, size)`: what belongs together. All three stay out of the backup.
- A piece: (a) row in `loose_pieces`, (b) write the object, (c) in one `Tx` delete that row, name the piece, make a replaced one loose, (d) delete the replaced object, then its row. A crash after (a), (b) or (c) leaves a loose row; the hourly sweep deletes object and row after one hour. A running transfer renews its row.
- Finish: claim the hash, copy to it inside S3, claim again, name the file; the pieces stay until then, so a crash means the client finishes again. Abort: all pieces loose in one `Tx`, then delete. Uploads untouched for 24 hours are aborted by the sweep.
- **Said openly:** I had written 4 to 6 before I read your answer of 06:20. It is one local commit, not pushed, and exists only on this machine. There its S3 tests passed (59), core, files and dav too (643); the whole server suite did not run. I redo it on `main` with 0.7, with new migration numbers.

**Question:** may I push that commit as `platform2/s3-pieces`, so that it is not lost? Without an answer it stays local.
