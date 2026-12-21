# Plugin business ownership and deployment inventory

Audited core main `7dbe83e651e7a766c9b9afd6011e1177a346b4c5` and plugins
main `03be5f514e0cab99a5c59805eb07d12e5d0da5e1`. "Source-owned" means the
domain implementation and its contract are reviewed in the plugin repo.
"Independently deployable" means the platform binary stays unchanged when an
approved plugin release is installed, upgraded, rolled back or disabled.
The first property does not imply the second.

| Surface | Authoritative source and deployed entrypoints | Why independent deploy/delete is not yet true |
| --- | --- | --- |
| Projects | Plugins main owns `plugins/projects/src/{domain,handlers,features,routes.rs}`. Its experimental `contracts/projects-read.wit` is `acloud:projects-read/lookup@0.2.0`, and the plugin separately owns the native `issue_summary` method. The connection is experimental, not in this pinned production graph. Core `plugins/native.lock` still pins `ec515c70...` (before the lookup and WIT). Host-side web DTOs still live under core `crates/api/src/projects*.rs`; Laravel mounts the generated routes in `server/src/routes/web.rs`. | `scripts/suite_plugins.py` materializes the pinned source into core/server/frontend for build. `Cloud.projects` is called directly by home, AI, notifications, rule jobs and reminders. Current sidebar still discovers by literal ID, not signed versioned contract. |
| Wiki | Plugins main owns `plugins/wiki/src/{domain,handlers,features,routes.rs}`; core's same native lock and script compile it. Core REST/page DTOs remain in `crates/api/src/wiki*.rs`. No Wiki WIT on either audited main. | Direct `Cloud.wiki` use by home, global search, AI and trash maintenance; generated native mounts and DB migration mapping remain build inputs. |
| Calendar / Contacts | Core owns `crates/core/src/{calendar,contacts}/`, `crates/api/src/{calendar,contacts}*.rs`, Laravel handlers and routes in `server/src/routes/web.rs`. CalDAV/CardDAV discovery, collection/resource and scheduling HTTP live in `crates/dav`. | Existing browser routes and DAV clients use the same domain and storage. Shares/notifications, external subscriptions, reminders and database upgrades are attached to core. Removing website routes would leave sync and dependency paths behind. |
| Mail | Core owns `crates/core/src/mail/`, `crates/api/src/mail*.rs`, `server/src/routes/mail.rs`, web/admin/attachment handlers, and `crates/mail` (SMTP, IMAP, outbound worker and WebMail). `server/src/console/mail_serve.rs` assembles the protocol streams. | Protocol listeners, queue/storage, auth and relay configuration, AI and webmail use native Core. An in-app plugin can't replace SMTP/IMAP startup/lifecycle merely by taking over the browser routes. |
| Chat / Meet | Core owns `crates/core/src/{chat,calls}/`, DTOs `crates/api/src/{chat,calls}.rs`, `server/src/routes/{chat,meet,rtc}.rs`, and `crates/matrix`. | Matrix compatibility, push and file sharing, HTTP streams, live rooms/guest access and RTC remain native dependencies. Existing integrations must survive moving business ownership, not just the front-end menu. |
| Forms / GitHub Projects / Paperless | Plugin source moved to plugins main, but exact Core main also still tracks `plugins/{forms,github-projects,paperless-ngx}` (WAT and manifests) with a legacy runtime. | Verify which bundled, installed and CI fixture sources consume the duplicates before removal. Preserve installed ABI and separately migrate signed GitHub Projects capabilities; no silent grants. |

There are no tracked WIT files on audited core main and exactly one tracked
WIT file on audited plugins main. This count excludes experimental branches,
generated code, untracked build overlays and external dependencies. It does
not imply HTTP/business contracts have disappeared: the API crate and
externally sourced native route code still contain those contracts.

## Platform vs application boundary

Platform-owned: authenticated actor and tenant/zone context, runtime limits,
admission/trust and lifecycle, generic routing/dispatch and capability
resolution, storage/files, identity/IAM primitives, events, jobs/streams,
and audit. Generic endpoints include the plugin app router, plugin actions,
assets, slots, and editor transport in `server/src/routes/plugins.rs`.
These should not hard-code Projects issue types, business permissions,
Calendar event behavior or Mail delivery semantics.

Application-owned: business import/export interfaces, REST presenters and
per-resource authorization, schemas/migrations and data retention, extension
point definitions, job implementations, and business protocol bindings.
A shared protocol front door (DAV/SMTP/IMAP/Matrix) may remain platform
plumbing, but a Calendar policy or Mailbox implementation is not promoted
to a generic runtime API solely because existing clients need it.

## First compatibility slice: Projects read-only summary

1. Keep the existing authenticated `GET /projects/{project}/issues/{key}`
   and its full element/page response, URLs, redirects and status semantics.
   The summary contract is not a replacement for the issue page. Do not
   add a public endpoint for the canary.
2. Upgrade the pinned source in a separately tested native compatibility
   change. Implement exact-version binding through a generic runtime
   provider registry: keys are owner, package/interface version and
   approved artifact/contract identity. Start with one production-shaped
   statically linked native provider registered outside the generic host,
   or an approved separately packaged provider only after the actual runtime
   limit gates pass. Keep Projects-owned WIT and bindings outside Core's
   generic runtime. Native registration is still not independent deployment.
3. Exercise an authenticated existing issue-page context with a single
   same-SDK component consumer. Resolve actor and tenant from the
   authenticated host and check caller grant and enabled provider at call
   time; the provider checks current issue/project permissions. The payload
   remains only key, summary and resolved state, with no supplied actor
   override or file metadata.
4. To establish independent deployment, release and test the separately
   admitted provider against an unchanged host binary. Require activation,
   disable, reinstall, upgrade/rollback and explicit data-preservation
   behavior, with deterministic absence/version mismatch, request/host
   cancellation and bounded execution on the production runtime.

## Compatibility gates

- Actual Laravel HTTP + PostgreSQL: existing issue page success, same
  response shape/URL, member/outsider and no-change for denied or disabled
  cases. Run `projects`, `projects_surfaces` and `projects_workflow` suites.
- Authorized native provider: member, missing/nonmember indistinguishable as
  applicable, revoke during installation, no out-of-scope fields or side
  effects; run the Projects `issue_summary_test.rs` provider test.
- Feature-gated same-path component check: exact signed contract binding,
  wrong version, inactive provider, deny caller, tenant mismatch, revocation
  after registration. Verify no per-app contracts are embedded in generic
  host and no default runtime/admission widening.
- For later Calendar/Contacts work, keep DAV method semantics, iCal/vCard
  bytes, ETags, sync tokens, sharing and data migrations under old/new
  compatibility tests. For Mail, independently gate web, SMTP/IMAP login
  and delivery/queue retry across upgrade/rollback; an HTTP-only test is
  insufficient.

Inventory evidence is static source inspection, not a production/deploy test.
