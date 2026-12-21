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
| Forms / GitHub Projects / Paperless | Plugin source moved to plugins main, but exact Core main also still tracks `plugins/{forms,github-projects,paperless-ngx}` (WAT and manifests) with a legacy runtime. | Verify which bundled, installed and CI fixture sources consume the duplicates before removal. Port useful workflows to the new signed component model; reject obsolete formats and never carry grants forward implicitly. |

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

## First complete cutover slice: independently installed Projects

1. Preserve the authenticated issue-page workflow and access rules. Keep the
   narrow read-only summary separate from the full issue page. No public
   canary endpoint and no new server alongside Laravel.
2. Build the Projects provider and an unrelated consumer independently from
   plugin-owned contracts. Use the same signed ACPKG admission, exact compiled
   type checks, scoped explicit approvals and per-call IAM used by third-party
   plugins. The provider owns its issue-level policy and persistence.
3. Prove the existing user workflow through the generic integrated runtime on
   real PostgreSQL, including missing/denied/disabled, grant revocation,
   tenant isolation, activation with an unchanged Core process, versioned
   upgrade and rollback, cancellation and hard resource limits. A static
   native link or a separate experiment is not this proof.
4. Remove the obsolete corresponding build-time coupling and transition code
   once the test passes. The global legacy plugin runtime is removed when its
   required product functions are represented in the supported path; no
   production-shaped release depends on both engines.

## Product regression gates

- Actual Laravel HTTP + PostgreSQL: Projects issue page and workflows retain
  their user-visible capabilities and access semantics. Move coverage from
  `projects`, `projects_surfaces` and `projects_workflow` onto the new path
  rather than deleting assertions.
- Signed provider and consumer: unknown or incompatible signatures and
  versions, missing/disabled endpoints, actor/tenant mismatch and revocation
  after registration fail closed, without exposing extra fields or file data.
- Calendar/Contacts: preserve DAV method, sync and sharing behavior. Mail:
  verify web, SMTP/IMAP login, queue/delivery retry and state retention across
  supported releases. Those are product protocol requirements, not an
  obligation to retain the experimental internal plugin ABI.

Inventory evidence is static source inspection, not a production/deploy test.
