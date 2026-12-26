# web: state of the work

Branch `platform2/nextcloud`, 26 December, 16:45 UTC. Merged with the trunk up to e7864152 (5efc0a1b). `shares` (eda79e36) came after that and is not merged here.

## Done, each a commit of its own

- **A whole list costs one query** (1e48431c). Test with 4,001 entries: 6 statements for each of trash, starred, shared and folder before, 2 now (the list and the rights of the person). Seen red.
- **Worse than I had written about fault 2: Android deletes pictures from the phone.** Its gallery takes an empty successful answer for "all deleted" and removes the downloaded copies (`GallerySearchTask.kt`, `parseMedia`); the files on the server stay. We gave exactly that answer. Since c92be603 a search that is not understood gets 400. **Please take at least this commit into the release.**
- **Fault 2, photo views and "recently modified"** (35b808b5). New listing `Of::Timeline` in `crates/files`: own and shared, rights as everywhere, `share_bits` for each row. At most 1,000 files an answer; if a client asked for more and there are more it gets 507, because it would take a short answer for a complete one. 2 statements with 8 and with 20,000 files each, own and shared. Measured once with 200,000 own, 200,000 shared and 100,000 in the trash: 0.1 to 0.9 s, favorites slowest. Zones: the way is the same `SEARCH`, held by `file_zone`.
- **Fault 3, file by number** (da9d0d03). Seen red: we also gave `4.png` for number 4.
- **`badge_news`** (1572ce0e): 50 people from 50 addresses.
- **`/.well-known/caldav` and `carddav`:** the calendar (`app/calendar` c2986750) and the contacts (`app/contacts` fa02e18c) claim them and lead to `/remote.php/dav/`. With the switch off the way still leads there, and there it is 404; without the apps nobody answers. So the sentence on the Settings page is true either way. Held by a test now (1572ce0e). An address of an app typed in by hand goes on working.

The bodies of iOS are taken from the source, without its explanatory comments. Android builds its body in code; mine is written by hand after `NcSearchMethod.java`. Files and commits stand in `docs/nextcloud-compat.toml`. `crates/nextcloud` now names `jiff`, which `core`, `people` and `search` have already; nothing new in the lock file.

## The whole suite on c0c50e16: red tests

2,174 passed, 19 failed, all 19 because the second node listens on `::1` and this machine has no IPv6: `component_http::clock` (6), `parts` (4), `parts_changes` (5), `parts_news` (1), `parts_outgoing` (3). `badge_news` passed this time.

To free disk space I deleted small test programs before their turn (`plugins`, `render`, `runtime`, `sandbox`, `search`, `store`, `xtask`, doc tests). Run again on 5efc0a1b: 570 passed, 1 failed, `acloud-runtime ready::tests::a_folder_that_forbids_running_code_is_not_used`: it expects `/proc` to be mounted `noexec`, here it is not. While that ran, the first lines of the new listing were already being written, so it is no clean run of one commit.

## What ran on 1572ce0e

`verify` 24 of 24, `acloud-nextcloud` 105 and 117, `timeline` and `whole_lists` 4, `file_zone` and `nextcloud` of the server 26, `badge_news` and `served::alone` 3 (twice). `clippy` of the workspace before the last two commits, of the crates concerned after them.

**Did not run:** the whole suite on 1572ce0e (starts now), browser suites since 767 px, WebKit, a real phone.

## Next

`platform2/after-release-web`: search of the apps, facts from the clients, the list for the thinner server. No questions open.
