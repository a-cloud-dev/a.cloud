# Files

`acloud-files` holds everything about files: folders, shares, public links, team folders, locks, uploads and content. It knows nothing of HTTP, apps or sign-in. `acloud-base` below it holds what every part of the core needs. Three complete uses are in `crates/files/examples/uses`.

## Four things to know

**Reading takes a connection, writing takes a `Tx`.** `db.connection()` gives the first, `db.begin()` the second. Several writes in one `Tx` happen together or not at all, with their activity and notices. A `Tx` takes its connection only at the first statement. The first write waits for its turn at the account before that, so a hundred uploads into one account occupy one connection. Therefore look things up first and give the connection back, then `begin`. A test with a pool of one connection finds a writing function that waits while it holds one.

**`Ctx` says who acts.** A person or a public link, the `Gate`, and which locks the caller may pass: those of the person, or only the tokens a WebDAV client sent. A function without `Ctx` decides nothing about rights; its caller has.

**`Gate` answers for rights.** Files computes from ownership and shares what somebody holds. The gate returns a `Lens`: for each of the 32 combinations of the five rights, what the rules of the administrator leave of it. The lens goes into the statement, so a page is cut after hidden files are gone. It is asked for in every call and never kept.

**Functions take sets.** There is no second function for a single file. `only(...)` takes the one entry or answers "not found".

## Find and list

`find` names files, by ids or by a path, and returns them in the order asked. What does not exist or may not be seen is missing.

`list(c, ctx, of, view, ask)` returns every kind of list. `Of` says which one, `View` sorts and filters, `Ask` says where the page starts and how long it is. Without a sort, each list has its own order: recent files by change, the trash by deletion, a search by relevance, everything else by name with folders first.

The cursor holds the values the last entry was sorted by, and its id. The next page is therefore right even when files arrive, or that entry was renamed or deleted meanwhile. The total is counted only when `Ask` wants it. Sorted by name, a file renamed meanwhile can still be missed. A sync client would delete it, so WebDAV sorts by `By::Id`, which never changes.

Over WebDAV a single folder with far more than 100,000 entries is refused with 507, because an answer is made in memory and bounded to 128 MiB.

## Who writes which table

`tables.toml` in each crate is the list. Only the owner writes; others may read.

| Module | Tables |
| --- | --- |
| `list`, `put`, `relocate`, `trash`, `homes`, `previews` | `nodes`, `stars`, `node_previews` |
| `versions` | `versions` |
| `history` | `file_activity`, `file_comments` |
| `shares` | `shares` |
| `teams` | `team_folders`, `team_folder_groups` |
| `locks` | `node_locks` |
| `properties` | `node_properties` |
| `blobs` | `dead_blobs` |
| `uploads` | `upload_reservations`, not part of a backup; chunks are files on disk |
| base: `settings`, `notices` | `settings`, `suite_notifications`, `notification_preferences` |

Statements of files read `users`, `groups` and `group_members` for names, quotas and membership.

The blob sweep also reads `plugin_component_artifacts`, `plugin_component_assets`, `plugin_blobs` and `plugin_artwork`, to keep every blob apps still name. This is a debt until apps have their own crate and answer that themselves.

## Content

`Blobs` stores content by its hash. Without a remote store the files in the data directory are the only copy. With one (`Remote`) new content goes there, and what already lies in `blobs/` stays and is still read. `read` and `start` ask the remote store and leave no file behind. `local` is for whoever needs a path: it fetches a copy into `copies/` and gives a `LocalCopy`, which holds the copy until it is dropped. Whoever stops naming a blob calls `release` in the same `Tx`, whoever starts naming one that already exists calls `hold`. These two are the only writers of `dead_blobs`.

A remote store may take hours for one file. `store` claims the content before it sends it, again every ten minutes and once more at the end, so the sweep never removes what is still arriving. With each claim it also marks the file in `staging/` as in use: the hourly sweep removes files there that nobody touched for a day, which only a stopped server leaves. Only a claim waits for the sweep, never the transfer.

All copies together stay within `S3_COPY_BYTES` (10 GB if not set). A file on its way counts with its full size before the first byte is written. Above the limit the copy used longest ago goes first, down to nine tenths of the limit. A copy in use is never removed, so files in use or on their way can exceed the limit for that time. A file larger than the limit goes right after use and pushes nothing out; `0` keeps no copy at all. Several processes may share the folder: a shared file lock marks a copy in use, a lock on `hash.part` lets one process fetch while the others wait, and `.total`, locked for every change, holds the sum. The operating system drops the locks of a process that dies. The hourly sweep counts anew and removes parts nobody is fetching. Only `copies/` is ever tidied, never `blobs/`, which may hold the only copy from the time before the remote store.

Each process fetches at most four copies at a time; whoever wants more waits before anything is written. Thumbnails give each person, or each address without a login, two of these places, so one full folder does not hold up the others. Several readers of one file share one fetch, and its failure. A copy is compared with its hash and synced before it gets its name. If file locks do not work in the data folder, the server says so in its log at the start.

Two installations never share one bucket and prefix. Equal content has the same name in both, so when one no longer needs a file, its sweep would remove it for the other as well. Give each its own bucket or its own `S3_PREFIX`.

What a person has on the way counts against the quota, over all servers. `Uploads::put_whole` for a whole file and `put_chunk` for a piece reserve the bytes in `upload_reservations` before they arrive and give them back when the upload ends or breaks; the hourly sweep forgets what a stopped server left. Pieces of uploads not finished yet count too. A file that says it has at most 1 MB is not reserved: one transaction less for each small file, and at most 32 of them are on the way per person and server.

Reading from the local disk uses at most 128 MB of buffers per process. Each person, or each address without a login, gets 16 MB of them (`Transfers::share`, `Blobs::read_for`). Once half of that is out, their next pieces are 64 KB instead of 512 KB, so many paused downloads do not stop the one that is read. Whoever sends content to a client uses `read_for`; `read` is for the server's own work. Never collect a whole file from `read_for`: the parts held count until they are dropped. A connection with an answer that waits to be taken is closed when less than 1 KB moves within `SERVER_IDLE_TIMEOUT`, unless another request on it is being worked on.

A zip of several files is written while it is sent (`server/src/support/archive.rs`): no temporary file, no copy, at most one read and one piece of about 64 KB in memory per download, besides the list of up to 100,000 names. The rights to a file are asked again when its turn comes; one that may no longer be read is named in the note at the end. If a source fails, the connection breaks without the end of the archive. Entries carry their sizes after the content, and files from 4 GB, archives from 4 GB and more than 65,535 entries use zip64.

The S3 client in the server follows no redirect. A stored file needs an `ETag` in the answer, joined parts need `CompleteMultipartUploadResult`, and a range needs status 206, so a sign-in page or an empty answer never counts as stored. It sends files over 64 MB in parts, larger ones when 10,000 parts would not hold the file, one part after the other. Parts are read from the file in blocks of 64 KB. If a part fails or the person leaves, the parts are removed at once. The hourly sweep removes what a crash left behind, once it is seven days old. For that the key needs `s3:ListBucketMultipartUploads` and `s3:AbortMultipartUpload`; without them the sweep only logs a warning.
