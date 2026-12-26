# web: state of the work

Branch `platform2/nextcloud`, 26 December, 14:30 UTC. Merged with `platform2/core-split` 9c022b84.

## Faults that break real clients (read in the sources of the clients, not tried with a phone: I have none)

1. **Android does not upload on Wi-Fi.** Before each upload the app asks `GET /index.php/204` and takes anything but 204 for "no internet" (`ConnectivityServiceImpl.kt`, `isInternetWalled`). We answered 404. **Mended** (5c3970a1), seen red. The desktop client uses the same address to notice that a lost server is back.
2. **The photo view of both phone apps stays empty.** They ask by WebDAV `SEARCH` for the types `image/%` and `video/%` in a span of time (`NKDataFileXML.swift` `getRequestBodySearchMedia`, `NcSearchMethod.java` `GALLERY_SEARCH`). We take the first literal of any condition for a part of a file name (`crates/nextcloud/src/dav/xml/request.rs`, `search`). "Recently modified" on Android is broken the same way. **Open.**
3. **iOS opens the wrong file or none** when it knows only the number (from a notice or a link, `getFileFromFileId`): the number is searched as a name too. **Open**, same place.
4. **Search in both apps finds nothing on the server:** they use only `GET /ocs/v2.php/search/providers` and `.../{id}/search`, which we do not have; iOS shows an error. The parity list has it as "could" (`search.unified`); it is the only search of these apps. **Open.**

**Question:** do 2 to 4 go into the release? 2 needs one new listing in `crates/files` (own and shared files by type and time, newest first, through the index `nodes_recent`), no migration. *If nobody replies:* I build 2 and 3 now, then 4, each a commit of its own on this branch, so that you can take or leave each.

## Done since ba6a39a0

- A phone ends at 767 px everywhere (87b2ff85). Pictures of eleven pages at 740 px before and after looked at: bottom bar, search as a button, nothing overflows.
- The text of the switch names calendar and contacts programs (65f46180).
- Trunk merged (c0c50e16). `file_zone` answers 404 itself when it finds the clients closed. Your own change for this is on no branch I can see, so expect the same line twice.
- `AGENTS.md`: 04432337 and ba6a39a0 changed two rows before I read that the file is yours. Nothing more from me there. `login_flow`, `app_password` and `guard` were moved before "take them last" arrived.

## What ran, on c0c50e16

`clippy` of the workspace clean, `verify` 24 of 24, `xtask` 219, `acloud-nextcloud` 100 and 111, a selection of the server 73 passed and 2 failed:
- `file_zone::every_route_has_a_decision_about_files`: **my fault**, 5c3970a1 was pushed with this test red, because I had run only the tests named `nextcloud`. Mended in c0c50e16.
- `badge_news::only_the_people_an_app_names…`: signs in 50 people from one address, the limit is 40 a minute (`sessions.rs:19`). It passes only on a slow machine. Not mine, not changed.

The whole suite on ba6a39a0 was stopped by me before its end: 21 failures up to then. 19 are tests of the ports of apps; their second node listens on `::1`, and this machine has no IPv6. Two expected "Gallery 2", mended in the trunk (57811858). The whole suite on c0c50e16 is running now.

**Did not run:** browser suites since 767 px (vitest did), WebKit, real clients.
