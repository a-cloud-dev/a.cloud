# web: state of the work

Order of 26 December, 11:50 UTC: the package `nextcloud`. Branch `platform2/nextcloud`, cut from 179cd08d (`platform2/core-split` 9610cc54 with my two parts of the server and 8c96a912). The orders before it are in this file at 179cd08d.

**1. The empty crate and the switch:** done.
- **What the framework offers:** a crate brings its routes, limits, sign-in, middleware and errors itself, by a `ServiceProvider` named once in `server/src/app.rs` (`docs/packages.md` of 0.3). Its routes outside the group `web` have no CSRF. The guard is a service that `Authenticate::via` finds. So no list of routes stays in `server` and no entry in the allowlist is needed.
- **The switch:** "Allow Nextcloud clients" in Settings, on by default, a row in `settings`, no migration. Kept in memory under the proof of rights, so there is no query per request, and another server hears of a change at once. It covers every route from today on, also those that still lie in `server`.
- **Off:** 404 without a body before network zone, limit, sign-in and audit trail.
- **Tests:** all 105 routes of the table `nextcloud`, 36 doors of WebDAV and near misses, each without, with a wrong and with the right password; the web pages before and after; an app at its own path under `/remote.php/dav`; two servers. Red seen for each of the three places where the switch stands.
- The health check of the image and of Traefik asks `/up` instead of `/status.php`, or a server with the switch off would count as ill.

**What it needs from the server:** the service `Cloud`, product name and address from the configuration, the address of the client, and for previews the painter of thumbnails.

**Which file goes where** (`server/src` to `crates/nextcloud/src`)
- `http/handlers/nextcloud/{status,capabilities,user,login_flow,app_password,sharees,autocomplete,avatar,notifications,webfinger}.rs` to `handlers/`; `routes/nextcloud.rs` to `routes.rs`
- `support/{ocs,ocs_xml,nextcloud}.rs` to `ocs.rs`, `ocs/xml.rs`, `version.rs`; the OCS half of `http/errors.rs` to `errors.rs`
- `http/guards.rs` to `guard.rs`, the one place that signs a client in; `services/avatars.rs`, `support/avatar.rs` to `avatars/`
- `crates/dav/src` to `dav/`, `crates/dav/tests` to `tests/dav`; `groupfolders.rs`, `preview.rs` to `handlers/`
- `shares.rs` waits for your word. `http/handlers/login_flows.rs` stays: it is a page of the web.

**Questions**, each with what is taken until answered:
- With the switch off an app answers at its own path, but `/remote.php/dav/` itself is closed, so a calendar program no longer finds the app by itself. Taken: closed, as you wrote "none of its routes".
- 719 or 767 px for "phone"? Both stay.
