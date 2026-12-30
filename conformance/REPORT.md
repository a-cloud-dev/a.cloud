# Client conformance report

Question: do the unmodified official Nextcloud apps for desktop, Android and iOS work against a.cloud? The runs are from 2026-12-15 and 2026-12-16, on the build of that day; no later run is recorded here. Everything below says what was run and with what; "not run" means not run.

## What was and was not tested

| client | how it was tested | what that proves | what it does not prove |
| --- | --- | --- | --- |
| Desktop sync engine | the real `nextcloudcmd`, versions 4.0.6 (Ubuntu package) and 35.0.6 (built from the v35.0.6 tag), 14 scenarios, request logs recorded by a proxy | login-free sync behaviour of the real engine: browse, up/down sync, chunked upload, resume, rename, move, delete, conflict, 2000 files, read-only share, quota, no-op second sync | the desktop GUI: login flow v2 in a browser, tray, sharing dialogs, activity, notifications, virtual files, push websocket |
| Android app | replay of the exact request sequences from the sources (android, android-library), parsers that follow the library's parsing | that every answer we send is accepted by the parsing code as read in the source | a run on a phone. Not the same as a test on a phone. |
| iOS app | replay of the sequences from NextcloudKit, Codable/SwiftyJSON rules re-implemented | same as Android | a run on an iPhone. Not the same as a test on a phone. |

`PHONE_CHECKLIST.md` is the ten minute check for a real phone. Until it has been done, Android and iOS are "not proven on a device".

Other clients run: litmus 0.17, rclone 1.60 (nextcloud mode), cadaver 0.28. davfs2 was not run (needs privileged FUSE).

## Control

Official Nextcloud 35.0.4 (Docker, PostgreSQL, no skeleton files), real nextcloudcmd 4.0.6, the same 14 scenarios: all 14 pass. s11 passed in a second run: in the first, Nextcloud itself answered one HTTP 500 on a MKCOL under load, which the suite tolerates in the control only. The mobile replay against the official server: 51 steps, 0 failed, 1 warning (Nextcloud's own v1 capabilities do not carry `checksums.supportedTypes` and `core.status.version` for the desktop request either, so these are not gaps of a.cloud).

What the control showed about Nextcloud itself: the root of a read-only share carries D and N, because it is a mount point, and listing an upload folder answers 405.

## Desktop engine against a.cloud

| scenario | 4.0.6 single server | 35.0.6 single server | 35.0.6, 2 replicas behind a proxy | 35.0.6, 3 replicas behind Traefik (https) |
| --- | --- | --- | --- | --- |
| s01 first sync down and up | pass | pass | pass | pass |
| s02 nested folders | pass | pass | pass | pass |
| s03 unicode, spaces, special names | pass | pass | pass | pass |
| s04 empty files | pass | pass | pass | pass |
| s05 300 MB chunked upload (3 chunk PUTs + MOVE .file) | pass | pass | pass | pass |
| s06 resume after aborted upload | pass | pass | pass | pass |
| s07 rename (local and remote) | pass | pass | pass | pass |
| s08 move | pass | pass | pass | pass |
| s09 delete | pass | pass | pass | pass |
| s10 conflict, both sides changed | pass | pass | pass | pass |
| s11 2000 small files | pass | pass | pass | pass |
| s12 read-only share | pass | pass | pass | pass |
| s13 quota exceeded | pass | pass | pass | pass |
| s14 second sync without transfers | pass | pass | pass | pass |

Each scenario asserts file contents (SHA-256), mtimes, sizes, and that the client journal's etag and file id equal the server's. Each run needs fresh accounts: files, shares and used quota of an earlier run produce false failures.

## Other WebDAV clients

- litmus 0.17 on /remote.php/dav/files/<user>/: basic 16/16, copymove 13/13, props 33/33, locks 40/40, http 4/4. One warning: DELETE with a URL fragment removes the collection; the server never sees the fragment, and the collection lies in the trash. The last build of these runs failed 11 of the lock tests, because an `UNLOCK` with a wrong token removed the lock. It now answers 409 (`crates/nextcloud/tests/dav/locks.rs`); no litmus run after that change is recorded.
- rclone 1.60 in nextcloud mode: 15/15 (about, mkdir, copy 45 MB, check SHA1, MOVE, COPY, directory move, delete, sync, purge). The chunk option of rclone is not in 1.60, so rclone chunked upload was not run.
- cadaver 0.28: put, get, ls, mkcol, mv, cp, propget, delete, rmcol and a byte-exact round trip pass.

## Mobile replay (not a phone test)

51 steps per run, covering status.php, anonymous auth probe, login flow v2 (including iOS token in the query string), capabilities v1 and v2, user info, terms of service, PROPFIND with each client's property list, MKCOL, PUT with fractional X-OC-MTime and X-NC-WebDAV-Auto-Mkcol, Android 6-digit and desktop 5-digit chunk upload, favourites (PROPPATCH, REPORT), SEARCH, MOVE with unicode, DELETE, trash list and restore, notifications, public share creation, app password. Result against a.cloud: 0 failed, 0 warnings, on a single server and on the 3-replica https stack. Against the official Nextcloud control the replay passes as well (51 steps, 0 failed, 1 warning), which validates the parsers.

Not covered by the replay: avatar download, thumbnails/previews, versions (the server does not advertise versioning), activity, user status, push registration, direct editing, end-to-end encryption, the real login approval in a browser (the poll is checked only for the "pending" 404 answer), logout DELETE of the app password.

## Soak

Demo stack (3 replicas, Traefik, https), 61 minutes, two real clients (35.0.6) and rclone as third participant plus direct WebDAV changes on one account; 774 rounds, about 5,000 file operations by the clients, files up to 70 MB, unicode names; replica 2 killed and started twice. After stopping all changes: server, client A and client B identical by SHA-256 for 420 files and 149 folders, etags consistent, no difference. Five conflict copies exist locally on one client only (by design, see below). Our replicas logged no 5xx; clients saw 502/504 from Traefik only while the killed replica was down, and recovered. Replica memory stayed between 46 and 141 MiB over the hour (start 73/75/87, end 89/85/81 MiB).

## Requirements and what they imply

`CLIENT_ENDPOINTS.toml` lists every request per client with source file. Facts that cost most to find and that the server must keep:

- poll token: desktop and Android send it in the form body, iOS in the query string; both must work.
- capabilities on both /ocs/v1.php and /ocs/v2.php; Android parser is strict about meta.message, data.version.*, core.pollinterval, files.bigfilechunking, files_sharing.resharing, theming.name/slogan/color; iOS Codable needs types exactly (files.locking is a string).
- desktop requires exactly 201 for a sync MOVE, oc:id, oc:permissions, getetag and size on every PROPFIND entry, `Content-Type: application/xml; charset=utf-8`, `HTTP/1.1 200` status lines, chunk MOVE answers with OC-FileId and ETag.
- Android uses 6-digit chunk names and trusts the listed sizes of numeric chunks when resuming; a truncated chunk must never be listed.
- iOS sends X-OC-MTime as a fractional number and `Overwrite: true` on PUT.
- do not advertise capabilities whose endpoints do not exist (notifications, notify_push, user_status, files.locking, end-to-end-encryption, directEditing).
- conflict copies stay on the client unless `uploadConflictFiles` is advertised.

## Known open items

- real phones: not tested.
- desktop GUI flows: not tested.
- litmus lock tests since the change to `UNLOCK`: no run recorded.
