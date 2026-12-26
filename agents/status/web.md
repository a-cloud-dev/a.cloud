# web: state of the work

**A fault for the release, mended with this push: the Android app does not upload.** Before every upload and every opening of a file outside a metered network the app asks `GET /index.php/204` (`ConnectivityServiceImpl.kt`, `isInternetWalled`). Anything but 204 counts as "no internet", and a.cloud answered 404: automatic uploads never start on Wi-Fi. The desktop client asks the same address to notice that a lost server is back. Both `/index.php/204` and `/204` now answer 204, closed by the switch like the rest. Seen red. Found in the sources of the clients (android 14d0a9fd, desktop e03d390c), not with a real phone: I have none here.

**Since ba6a39a0:** a phone ends at 767 px everywhere (87b2ff85; pictures of eleven pages at 740 px before and after looked at: bottom bar, search as a button, nothing overflows), the text of the switch names calendars and contacts (65f46180). 04432337 and ba6a39a0 changed two rows of `AGENTS.md` before I read that the file is yours; nothing more from me there.

Order of 26 December, 11:50 UTC: the package `nextcloud`. Branch `platform2/nextcloud`, cut from 179cd08d (`platform2/core-split` 9610cc54 with my two parts of the server and 8c96a912). The orders before it are in this file at 179cd08d.

**1. The empty crate and the switch:** done.
- **What the framework offers:** a crate brings its routes, limits, sign-in, middleware and errors itself, by a `ServiceProvider` named once in `server/src/app.rs` (`docs/packages.md` of 0.3). Its routes outside the group `web` have no CSRF. The guard is a service that `Authenticate::via` finds. So no list of routes has to stay in `server`.
- **The switch:** "Allow Nextcloud clients" in Settings, on by default, a row in `settings`, no migration. Kept in memory under the proof of rights, so there is no query per request, and another server hears of a change at once. It covers every route from today on, also those that still lie in `server`.
- **Off:** 404 without a body before network zone, limit, sign-in and audit trail.
- **Tests:** all 105 routes of the table `nextcloud`, 36 doors of WebDAV and near misses, each without, with a wrong and with the right password; the web pages before and after; an app at its own path under `/remote.php/dav`; two servers. Red seen for each of the three places where the switch stands.
- The health check of the image and of Traefik asks `/up` instead of `/status.php`, or a server with the switch off would count as ill.

**What it needs from the server:** the service `Cloud`, product name and address from the configuration, the address of the client, and for previews the painter of thumbnails.

**2. `files-2b` merged** (8e9cd057). The new check `agents` was on the old form of `xtask` and is adapted.

**3. Everything without files, and the group folders** (04432337): status, capabilities, user, login flow, app password, sharees, autocomplete, avatars, notifications, webfinger, their routes, the envelope of OCS and its errors. `guard.rs` is the one place that signs a client in.
- **Found and mended:** a sign-in of a client through `/login/v2/poll` was missing in the audit trail, only `/index.php/login/v2/poll` was recorded. Seen red.
- `xtask` checks routes, handlers and inputs of the crate by the same rules as those of `server`.

**4. WebDAV and previews:** done with this push. `crates/dav` is gone, its code is `src/dav`, its tests `tests/dav`; `AGENTS.md`, compat, parity and feature map follow.
- The switch now stands inside the router of WebDAV, so nobody can mount it without. The painter of thumbnails stays in `server`; the crate asks for it through one trait (`Previews`).
- `ClientAddress` moved to `acloud_core::access`, beside `FilesClosed`: many handlers of the web need it too.
- One entry in the allowlist, with its reason: `src/dav/mod.rs` is an axum router, as the framework refuses methods such as PROPFIND at the start.
- **Byte for byte:** 2,137 requests over the table `nextcloud` and 12 near misses (four sign-ins, up to four bodies, JSON and XML; status, headers, body) compared with 8e9cd057, nonces, tokens, ids and times masked. 2,129 are the same. **8 differ, and I correct 04432337:** its comparison ran before the mending of the audit trail, not after. `POST /login/v2/poll` with broken JSON now answers 404 `[]` like its twin under `/index.php`, before it was 400. No client sends that; it stays unless you object. WebDAV itself is not in this comparison, there its own tests decide.

**Still in `server`:** `shares.rs` with its routes until your word; `http/handlers/login_flows.rs` for good, a page of the web; the network zone, which holds for web and clients alike.

**Ran:** clippy for `acloud`, `acloud-core`, `acloud-nextcloud`, `xtask`; `xtask verify` 24 of 24, its tests 219; `acloud-nextcloud` 100 and 111 (those of WebDAV unchanged but for the name of the crate); of the server suite `nextcloud flow file_zone served preview thumb address wrong_keys plugin_files public audit instance_settings` 98 passed, 2 ignored. **Did not run:** the rest of the server suite, browser suites, conformance against real clients.

**Next:** shares, on your word.

**Questions**, each with what is taken until answered:
- With the switch off an app answers at its own path, but `/remote.php/dav/` itself is closed, so a calendar program no longer finds the app by itself. Taken: closed, as you wrote "none of its routes".
- 719 or 767 px for "phone"? Both stay.
