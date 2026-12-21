# a.cloud Platform 2.0: baseline and migration

This is an incremental migration, not a second application. The AS-IS audit uses the exact revisions below. Stable APIs, user data, URLs and permission semantics are compatibility requirements. Proposed boundaries below are not shipped behavior.

## Repository ownership

| Repository | Audited revision | Current responsibility and migration scope |
|---|---|---|
| a.cloud | `39e8470ef2b3f79aaa1e471e61672993a0e40ba5` | Laravel application, core platform, SDK/CLI, host, native protocol and editor adapters, web shell, deployment. Own canonical WIT and runtime conformance. |
| plugins | `108bf855297c858049ab14990457c232da3b63e2` | First-party plugin source, native suite assembly inputs and independent plugin packages. Wiki and Projects are pinned to `ec515c70e77f1249bbaa67ebc74951422ca95245` by the audited core. Own separate reference consumer and app releases once contracts exist. |
| registry | `efac415473104ce511524049faddc639d8a8029b` | Registry metadata and validated, signed distribution. Admission and trust stay separate from runtime placement. |
| workspaces | `9cc5b6779390dde0d15f3fda8309a127827ac996` | Workspace bundles and templates. Consumers of package and version metadata, not owners of component placement. |
| .github | `e7122d5a1e2f4af811ac74be5b939fb0cf235ad5` | Organization defaults. Repository-local build and release rules remain in their corresponding repositories. |

## Dependency and runtime map

```mermaid
flowchart TD
  Web["Browser: Inertia/React, editor workers"] --> Laravel["Laravel Rust HTTP, sessions, routing and policy"]
  Proxy["Customer HTTP reverse proxy"] --> Laravel
  Clients["Mail and realtime clients"] --> Protocol["Native SMTP/IMAP or SFU/TURN endpoints"]
  Laravel --> Core["Cloud façade: platform services + business domains"]
  Laravel --> Manager["PluginManager: install, enable, invoke, reload"]
  Manager --> Guard["Authorization, capability scopes, zone checks"]
  Guard --> Legacy["Core Wasm modules: bounded Wasmtime"]
  Guard --> Sidecar["HTTP sidecar or zone worker"]
  Legacy --> Bridge["String/JSON HostBridge"]
  Bridge --> Core
  Protocol --> Core
  Core --> Data["PostgreSQL, blobs, search and event backends"]
  Laravel --> Child["Sandboxed native Office/PDF/render/extract processes"]
  Laravel -. proposed typed dispatch .-> Embedded["Optional embedded Component Model runtime"]
  Embedded -. narrow contracts .-> Core
```

- The root Cargo workspace includes `crates/*`, `server` and `xtask`, with separate editor/engine workspaces. The server composes local crates and Laravel Rust 0.3 ([Cargo.toml](../../Cargo.toml), [server/Cargo.toml](../../server/Cargo.toml)); native engine pins and browser builds remain independent.
- [server/src/app.rs](../../server/src/app.rs) registers migrations, session authentication, health, web/stateless routes, trusted proxies, middleware and scheduled ticks. [server/src/services/cloud.rs](../../server/src/services/cloud.rs) is the Laravel DI seam for shared services and the existing lazy PluginManager. Register an optional runtime here after the isolated proof, not another public web server.
- [crates/core/src/lib.rs](../../crates/core/src/lib.rs) assembles `Cloud`: identity/IAM, files and blobs, platform settings, search, events and a shared database pool coexist with Mail, Calendar, Contacts, Projects, Wiki and other domains. Shared SQL is currently owned by `crates/core`; coordinate any change with the repository's boundary checks. Replacing the whole object with another global facade does not create isolation.
- [scripts/suite_plugins.py](../../scripts/suite_plugins.py) mounts Projects/Wiki domain, handlers, permissions and React sources from [plugins/native.lock](../../plugins/native.lock) into the core/server build. At the pinned revision Projects uses `PgPool`, Files and IAM and supplies native Laravel routes for issues, comments, attachments and boards. The code is source-external but still statically linked and shares platform data access.
- [events.rs](../../crates/core/src/events.rs) has PostgreSQL notifications and NATS fan-out, not durable delivery; [jobs.rs](../../crates/core/src/jobs.rs) provides advisory-lock job exclusion, not a general durable scheduler. Laravel ticks are entry points, not delivery guarantees. The existing [plugin outbox](../../crates/core/migrations/1017_plugins.sql) persists jobs with retry/availability and [claim/retry logic](../../crates/core/src/plugins/data.rs), but does not yet model typed subscriber deliveries, tenant/consumer identity or the same-transaction Projects write. Reuse it as the starting point; do not build a parallel generic queue.
- Web uses existing Inertia routes and the suite component library. Office engines, parsers, replay and conversion remain in native workers or the existing browser Wasm builds. [deploy](../../deploy) already includes standalone Compose, optional role-specific services and ingress/Helm examples.

## Public and internal API inventory

| Surface | Current contract | Migration treatment |
|---|---|---|
| Browser application | `crates/api/routes.toml`, generated types and Laravel routes, Inertia props, scoped contribution slots | Preserve entry points and shell; version plugin-owned extension points separately. |
| Clients and automation | WebDAV/OCS and discovery, SMTP/submission/IMAP, Matrix, RTC and MCP | Preserve client compatibility and isolate protocol listeners from typed business interfaces. |
| Legacy plugin invocation | [manifest](../../crates/plugins/src/manifest.rs) accepts `wasm`, `http`, `builtin`; [manager](../../crates/plugins/src/manager.rs) dispatches after capability/zone checks | Leave operational. Introduce a distinct experimental component runtime; fail closed on unknown targets. |
| Legacy host ABI | [host_api.rs](../../crates/plugins/src/host_api.rs): string/JSON KV, collections, links, users, files, events; bridge holds all of `Cloud` | No generic JSON invoke in new stable ABI. Put narrow versioned service adapters between WIT and the current native providers. |
| Remote invocation | [http_sidecar.rs](../../crates/plugins/src/http_sidecar.rs) uses legacy action/JSON and zone dispatch | Compatibility path, not proof of typed caller delegation. Treat on-prem/external placement as operator binding. |
| Distribution | [package.rs](../../crates/plugins/src/package.rs) verifies package metadata, digest and declared signature; current size/entry ceilings 16 MiB compressed, 48 MiB expanded, 256 entries | Keep verification and limits; validate typed exports against actual component, not only manifest declarations. Do not mix registry publishing with runtime registration. |
| Inter-app UI | Declarative contribution targets and pinned a.cloud UI assets | Keep the design system and existing contributions; explicitly version and authorize provider-owned slots. No ambient session tokens or arbitrary peer DOM access. |

## Target ownership and rollout

| Retain in the platform | Extract behind contracts | Preserve as native or hybrid |
|---|---|---|
| Lifecycle, IAM, tenants, policies, configuration, secrets, registry, verification, storage/block streaming primitives, audit, events/jobs infrastructure, gateway and resource governance | Projects and Wiki first, then Calendar and Contacts; split Drive UI and domain from generic files/blob capabilities | Office engines and safe subprocesses, Mail protocol listeners/delivery, Matrix services, Meetings SFU/TURN, Photos binary/media processing and AI inference |
| Reference resolution and authorization hooks | Resource ownership and typed export belong to each app | Native in-process providers are explicitly trusted, not sandboxed add-ons |

1. Keep all existing feature flags and deployment defaults. Isolated canary: compiled WIT provider and consumer linked in one embedded runtime; verify success, type/missing-provider failures and clean shutdown without Kubernetes or an external broker.
2. Use the existing Projects service to expose a read-only issue summary through current membership authorization. Retain issue IDs, existing app routes and data. Add a deployed integration fixture using the existing Projects issue-sidebar concept, not another public GitHub app: the legacy `github-projects` package is a compatibility fixture and its local WAT currently hardcodes sample data.
3. Prove a versioned event, retry/idempotency and plugin-owned persisted data under a scoped principal, with real PostgreSQL and a browser. Keep native writes until parity. Use a transactional outbox only for workflows that require durable delivery. Standalone must keep working without NATS/JetStream.
4. Introduce package capability and compatibility validation, explicit provider binding and bounded runtime selection. Stabilize the minimum useful WIT interfaces, add golden compiled-component and legacy package fixtures, and keep a documented sunset plan; no breaking mass upgrade.
5. Extract domain writes and data only with dual-read or staged cutover, backup/restore and rollback tests. No destructive migration or replacement deployment at this stage.

## Gates

- The performance matrix is in [baseline.md](baseline.md). Until it has measured comparable data, do not claim throughput gains or retire Wasmtime.
- The [architecture decisions](decisions.md) record the trust, placement and compatibility boundaries. A local canary is not a tenant-safe production interop path.
- Existing stacked feature PRs retain their history. Shared App CI failures on the audited main and branch-specific failures must be distinguished. Rebaseline useful branches before merging; no release or deployment is triggered by this audit.
