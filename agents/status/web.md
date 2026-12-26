# web: state of the work

Order of 26 December, 11:50 UTC: the package `nextcloud`. Branch `platform2/nextcloud`, cut from 179cd08d (`platform2/core-split` 9610cc54 with my two parts of the server and 8c96a912). The orders before it are in this file at 179cd08d.

**1. The empty crate and the switch:** done.
- **What the framework offers:** a crate brings its routes, limits, sign-in, middleware and errors itself, by a `ServiceProvider` named once in `server/src/app.rs` (`docs/packages.md` of 0.3). Its routes outside the group `web` have no CSRF. The guard is a service that `Authenticate::via` finds. So no list of routes has to stay in `server`.
- **The switch:** "Allow Nextcloud clients" in Settings, on by default, a row in `settings`, no migration. Kept in memory under the proof of rights, so there is no query per request, and another server hears of a change at once. It covers every route from today on, also those that still lie in `server`.
- **Off:** 404 without a body before network zone, limit, sign-in and audit trail.
- **Tests:** all 105 routes of the table `nextcloud`, 36 doors of WebDAV and near misses, each without, with a wrong and with the right password; the web pages before and after; an app at its own path under `/remote.php/dav`; two servers. Red seen for each of the three places where the switch stands.
- The health check of the image and of Traefik asks `/up` instead of `/status.php`, or a server with the switch off would count as ill.

**What it needs from the server:** the service `Cloud`, product name and address from the configuration, the address of the client, and for previews the painter of thumbnails.

**2. `files-2b` merged** (8e9cd057). The new check `agents` was on the old form of `xtask` and is adapted.

**3. Everything without files, and the group folders, lies in the crate:** done with this push.
- Status, capabilities, user, login flow, app password, sharees, autocomplete, avatars, notifications, webfinger, group folders, their routes, the envelope of OCS and its errors. `guard.rs` is the one place that signs a client in. The product name is a section of the crate's own configuration.
- **Byte for byte:** all routes of the table `nextcloud` and 12 near misses, four sign-ins (none, wrong, person, administrator), four bodies, JSON and XML, with headers and audit trail: 31,514 lines recorded before and after the move, no difference (only nonces, tokens, ids and times are masked).
- **Found and mended:** a sign-in of a client through `/login/v2/poll` was missing in the audit trail, only `/index.php/login/v2/poll` was recorded. Seen red.
- `xtask` checks routes, handlers and inputs of the crate by the same rules as those of `server`. One entry in the allowlist, with its reason: the router of WebDAV, as the framework refuses methods such as PROPFIND at the start.
- **Still in `server`:** `shares.rs` until your word, `preview.rs` until the next step (it needs the painter of thumbnails), `http/handlers/login_flows.rs` for good: a page of the web.
- **Ran:** clippy for `acloud`, `acloud-nextcloud`, `xtask`; `xtask verify` 24 of 24, its tests 219; `acloud-dav` 206 (after the merge); of the server suite `audit nextcloud flow file_zone hardening instance_settings served sso` 97 passed, 18 ignored (they need a package or a provider). **Did not run:** the rest of the server suite, browser suites, conformance against real clients.

**Next:** `crates/dav` with its tests to `dav/` and `tests/dav`, previews, documents and the table in `AGENTS.md`.

**Questions**, each with what is taken until answered:
- With the switch off an app answers at its own path, but `/remote.php/dav/` itself is closed, so a calendar program no longer finds the app by itself. Taken: closed, as you wrote "none of its routes".
- 719 or 767 px for "phone"? Both stay.
