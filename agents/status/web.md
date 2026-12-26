# web: files in S3 made complete

Order of 26 December, 05:55 UTC, branch `platform2/s3-complete`, cut from e7921aff. `platform2/release-faults` is finished: f966e68f, its results are in this file there.

**What I found first:** I had seen the four faults on `release-docs`. This branch holds `platform2/uploads`, and there backup, search, previews and zip already ask the one store. What is still missing is below.

**How I mean to do it**
1. Tests with a whole server and the stand-in for S3 for backup and restore, search in text and documents, previews, zip. Where they are green from the start I say so.
2. Backup copies straight from the store into its folder and checks the hash; no copy in between.
3. Search reads only the beginning of a text; documents and previews above their limit are refused before anything is fetched.
4. Content goes to S3 in parts while it arrives. At most one part (64 MB) of an upload lies on the local disk. What is larger than one part gets a name for the time of the transfer and is copied to its hash inside S3, in pieces, so any size works.
5. Pieces of one upload become objects in the same store, on disk as in S3, and two tables say which belong together. So any server can take the next piece or finish. `Uploads` no longer touches files itself.
6. Every object that has no hash yet is in a table before it is created, so the hourly sweep finds what a crash left behind, without a list from S3.
7. Not planned: thumbnails and copies stay a cache of each server; uploads in pieces that run during the update start again.
8. `docs/services.md` and `docs/core/files.md` at the end, with what is true and what was never tried (a real S3).
