# Files

`acloud-files` holds everything about files: folders, shares, public links, team folders, locks, uploads and content. It knows nothing of HTTP, apps or sign-in. `acloud-base` below it holds what every part of the core needs. Three complete uses are in `crates/files/examples/uses`.

## Four things to know

**Reading takes a connection, writing takes a `Tx`.** `db.connection()` gives the first, `db.begin()` the second. Several writes in one `Tx` happen together or not at all, with their activity and notices. A `Tx` takes its connection only at the first statement. The first write waits for its turn at the account before that, so a hundred uploads into one account occupy one connection. Therefore look things up first and give the connection back, then `begin`. A test with a pool of one connection finds a writing function that waits while it holds one.

**`Ctx` says who acts.** A person, an agent acting for a person, or a public link, the `Gate`, and which locks the caller may pass: those of the person, or only the tokens a WebDAV client sent. A function without `Ctx` decides nothing about rights; its caller has. Agents never administer, not even those of an administrator: the crates an agent acts through (`crates/assistant`, `crates/mcp`, `crates/tools`) may only build `Ctx::agent`, which `cargo xtask verify` checks (`agents`). What somebody confirms in the page himself gets the `Ctx` of the person from the handler.

**`Gate` answers for rights.** Files computes from ownership and shares what somebody holds. The gate returns a `Lens`: for each of the 32 combinations of the five rights, what the rules of the administrator leave of it. The lens goes into the statement, so a page is cut after hidden files are gone. Files asks for it in every call and never keeps it; the gate answers from the rules it holds under the proof of the rights revision, so a rule counts everywhere after 4 seconds at most. Asked for an action, the gate gives a `Verdict`. A refusal by a rule carries a `Refusal`; whoever refuses hands it to `Gate::refused`, which queues it for the audit trail without waiting.

**Functions take sets.** There is no second function for a single file. `only(...)` takes the one entry or answers "not found".

## Find and list

`find` names files, by ids or by a path, and returns them in the order asked. What does not exist or may not be seen is missing.

`list(c, ctx, of, view, ask)` returns every kind of list. `Of` says which one, `View` sorts and filters, `Ask` says where the page starts and how long it is. Without a sort, each list has its own order: recent files, the timeline and a search by change, the trash by deletion, everything else by name. Folders come first only when a sort or a filter is chosen. Recent files and a search end at 1,000 entries.

The cursor of a folder is the name of the last entry. With a sort or a filter it holds the values that entry was sorted by, and its id. The next page is therefore right even when files arrive, or that entry was renamed or deleted meanwhile. The other lists without a sort count how many entries were shown. The total is counted only when `Ask` wants it. Sorted by name, a file renamed meanwhile can still be missed. A sync client would delete it, so WebDAV does not page: `whole` reads the folder in one piece.

Over WebDAV a single folder with far more than 100,000 entries is refused with 507, because an answer is made in memory and bounded to 128 MiB.

## Homes and team folders

Every account that owns files has a home, its topmost folder. `homes::open` makes it, `homes::hand_over` gives everything of one account to another, into a new folder there. While that runs, the receiver keeps what had been shared with them before and sees nothing else of it. Whether the files fit is checked when a hand-over begins, for that one alone: two hand-overs to one receiver may together exceed their quota. Nothing is lost then; the receiver cannot add files until there is room again. What the receiver shares on from entries already moved counts like the shares of an owner: the rights of the person who leaves no longer cap it, and when the share they had been given expires, only the next sweep ends it. A team folder is a folder of an account that belongs to no person. `teams` makes, changes and purges it, but does not write accounts: `crates/people` does. `acloud_core::teams` calls both in one `Tx`, so there is never an account without its folder. The people crate knows no files and asks for homes through the trait `Homes`, which `crates/core/src/homes.rs` answers with the functions here.

## Who writes which table

`tables.toml` in each crate is the list. Only the owner writes; others may read.

| Module | Tables |
| --- | --- |
| `list`, `put`, `relocate`, `trash`, `homes`, `previews` | `nodes`, `stars`, `node_previews` |
| `versions` | `versions` |
| `usage`, limits | `file_counts`, kept by triggers on `nodes` and `versions` |
| `history` | `file_activity`, `file_comments` |
| `shares` | `shares` |
| `teams` | `team_folders`, `team_folder_groups` |
| `locks` | `node_locks` |
| `properties` | `node_properties` |
| `blobs` | `dead_blobs`, and `loose_pieces`, not part of a backup |
| `uploads` | `open_uploads`, `upload_pieces`, `upload_reservations`, none part of a backup |
| base: `settings`, `notices` | `settings`, `suite_notifications`, `notification_preferences` |

Statements of files read `users`, `groups` and `group_members` for names, quotas and membership.

The blob sweep also reads `plugin_component_artifacts`, `plugin_component_assets`, `plugin_component_files`, `plugin_blobs` and `plugin_artwork`, to keep every blob apps still name. These tables belong to apps.

## Content

`Blobs` stores content by its hash. Without a remote store the files in the data directory are the only copy. With one (`Remote`) new content goes there, and what already lies in `blobs/` stays and is still read. `read` and `start` ask the remote store and leave no file behind. `local` is for whoever needs a path: it fetches a copy into `copies/` and gives a `LocalCopy`, which holds the copy until it is dropped. Whoever stops naming a blob calls `release` in the same `Tx`, whoever starts naming one that already exists calls `hold`. These two are the only writers of `dead_blobs`.

A remote store may take hours for one file. `store` claims the content before it sends it, again every ten minutes and once more at the end, so the sweep never removes what is still arriving. Only a claim waits for the sweep, never the transfer.

**Room on the way.** What a person has on the way counts against the quota, over all servers. `Uploads::put_whole` for a whole file and `put_chunk` for a piece reserve the bytes in `upload_reservations` before they arrive and give them back when the upload ends or breaks; the hourly sweep forgets what a stopped server left. Pieces of uploads not finished yet count too. A whole file that says it has at most 1 MB is not reserved: one transaction less for each small file, and at most 32 of them are on the way per person and server.

**Read buffers.** Reading from the local disk uses at most 128 MB of buffers per process. Each person, or each address without a login, gets 16 MB of them (`Transfers::share`, `Blobs::read_for`). Once half of that is out, their next pieces are 64 KB instead of 512 KB, so many paused downloads do not stop the one that is read. Whoever sends content to a client uses `read_for`; `read` is for the server's own work. Never collect a whole file from `read_for`: the parts held count until they are dropped. A stream whose own unread parts fill the whole share fails with a sentence that says so, because nothing but its consumer could free them; a network connection never holds that much of one answer, so a slow client is not cut off. A connection with an answer that waits to be taken is closed when less than 1 KB moves within `SERVER_IDLE_TIMEOUT`, unless another request on it is being worked on.

**Pieces.** What arrives and has no hash yet is a piece with a random name, in `pieces/` on the disk or in the store. The name never leaves the server: whoever sends or joins pieces names the person and the upload. Its row in `loose_pieces` is written before the first byte is stored. The same `Tx` that takes the piece into `upload_pieces` removes that row and closes the reservation of space. Whatever is still loose after an hour is removed by the sweep, in the store together with its unfinished parts, so a crash at any point leaves a row that leads to the rest. A piece the store does not let go is tried again an hour later and does not hold up the others; after 20 of them the sweep stops until the next hour.

With a remote store a file up to one part (64 MB) is written to the disk, hashed and sent under its hash. A larger one goes out part by part as a piece while it is hashed, and the store copies it to its hash at the end. At most `parts_at_once` parts lie on the disk for the whole process, by default what half of the free space at the start holds, between 4 and 256. `sent_by` names the person bytes come from: one person holds at most a quarter of the places and waits for their own before they line up with the others. The server ends a request whose body rests, so a silent client gives its place back. A body that ends within a sixty-fourth of a part takes no place. The pieces of an upload are read back, hashed as one file and stored the same way. Each piece has a hash of its own in `upload_pieces`: one that is missing, too short or holds other bytes makes the upload fail and keeps the pieces. If the store closes the connection, for example because reading rested while a part was sent, the piece is read on from where it ended; three failures in a row without a byte end the attempt.

All copies together stay within `S3_COPY_BYTES` (10 GB if not set). A file on its way counts with its full size before the first byte is written. Above the limit the copy used longest ago goes first, down to nine tenths of the limit. A copy in use is never removed, so files in use or on their way can exceed the limit for that time. A file larger than the limit goes right after use and pushes nothing out; `0` keeps no copy at all. Several processes may share the folder: a shared file lock marks a copy in use, a lock on `hash.part` lets one process fetch while the others wait, and `.total`, locked for every change, holds the sum. The operating system drops the locks of a process that dies. The hourly sweep counts anew and removes parts nobody is fetching. Only `copies/` is ever tidied, never `blobs/`, which may hold the only copy from the time before the remote store.

Each process fetches at most four copies at a time; whoever wants more waits before anything is written. Thumbnails give each person, or each address without a login, two of these places, so one full folder does not hold up the others. Several readers of one file share one fetch, and its failure. A copy is compared with its hash and synced before it gets its name. If file locks do not work in the data folder, the server says so in its log at the start.

Two installations never share one bucket and prefix. Equal content has the same name in both, so when one no longer needs a file, its sweep would remove it for the other as well. Give each its own bucket or its own `S3_PREFIX`.

A zip of several files is written while it is sent (`server/src/support/archive.rs`): no temporary file, no copy, at most one read and one piece of about 64 KB in memory per download, besides the list of up to 100,000 names. The rights to a file are asked again when its turn comes; one that may no longer be read is named in the note at the end. If a source fails, the connection breaks without the end of the archive. Entries carry their sizes after the content, and files from 4 GB, archives from 4 GB and more than 65,535 entries use zip64.

The S3 client in `crates/s3` follows no redirect. Every body is signed with its SHA-256, so the store refuses one that changed on the way. After parts are joined or copied the size of the object is asked and must be the size that was sent. A stored file needs an `ETag` in the answer, joined parts need `CompleteMultipartUploadResult`, and a range needs status 206, so a sign-in page or an empty answer never counts as stored. It sends files over 64 MB in parts, one after the other; the size of a part doubles after every 2,500 up to eight times, but never beyond the share of one person. Copies inside the store go in parts as well. Parts are read from the file in blocks of 64 KB. If a part fails or the person leaves, the parts are removed at once. The hourly sweep removes what a crash left behind, once it is seven days old. For that the key needs `s3:ListBucketMultipartUploads` and `s3:AbortMultipartUpload`; without them the sweep only logs a warning. The tests run against the stand-in in `acloud_s3::testing`; those against a real S3 server are in `docs/services.md`.
