# Component binding graph

Apps are WebAssembly components. The core stores the signed artifacts, the approvals of the administrator, immutable deployment generations, the capability grants and their audit trail (`crates/apps`, `crates/rights`). It does not run a component there. `crates/runtime` runs them and `crates/engine` connects the two. The engine is part of every server: `serve` starts it. With no active generation the server runs and calls to apps answer 503.

## Scope

a.cloud has no tenant concept. Approvals, generations, grants, the revision and the active pointer are keyed by a `scope` string; `default` is the one the host uses. Artifacts, signing authorities and whether an app is switched on are instance-wide. Nothing administers scopes: a scope exists once something is written to it.

## Artifacts

An artifact is content addressed, immutable and signed by a trusted authority. The host verifies the signature, inspects the real component types and stages the digest with its manifest, its versioned imports (required or optional) and its exports. The core trusts that list; it does not read the component.

The first staged artifact pins a plugin id to its signing authority, in the database as well as in code. Another authority is refused with `ComponentError::ForeignPublisher`, so it cannot inherit grants or approvals. Publisher transfer and authority key rotation are not supported. Deleting an app removes its grants and approvals together with the pin.

## Resolution

`resolve_components` is pure. A candidate set holds one digest per app. An import binds to the one approved provider in the set that exports the same interface with the same major version (same minor for 0.x) and at least the imported version. Every 0.0.z is compatible with itself only. Pre-releases match only themselves. Required imports without a binding fail; optional ones without an approval stay unbound; an approved provider with no acceptable version fails either way. Cycles, ambiguity and the limits `MAX_COMPONENT_NODES`, `MAX_COMPONENT_EDGES` and `MAX_COMPONENT_DEPTH` are errors. The order lists providers before consumers.

## Activation and rollback

The host plans outside a transaction, type checks and prepares the workloads, then activates with the revision it saw. Activation locks the scope, the apps and the authorities in that order, resolves again and writes the new generation and the active pointer in one transaction. Approval changes and activations move the revision. Any failure leaves the earlier generation active. Rollback writes the members and edges of a retained generation as a new generation and fails if one of its approvals, a signature trust or an app is gone. The active generation and `KEPT_EARLIER_GENERATIONS` (5) before it are kept. An app with an artifact in a retained generation cannot be deleted.

## Old versions

The hourly clean-up `sweep-storage` removes stored versions nobody needs: the artifact, the approvals of that version and the generations that contain it, and then its files. Of an app it keeps the live version and the one that was live before the last change that lasted, everything used within 7 days but no more than the last 20 versions it replaced, and every version that was staged and never went live, however old. An app that is switched off keeps its last version and the one before. So the way back is to the version before, not to any of the last five, and the page of an app offers only what is still stored. The number and the digest of a removed version stay in `plugin_component_versions`: the same number with other content is refused as before, the same content may be staged again. Versions that were stored before a server knew this rule stay until the app is removed: only what was live at the update, and what goes live after it, is ever cleaned up.

A server that was away takes the live version from the database when it comes back and needs no older file. A restored backup brings its old versions together with their files, and the clean-up removes them again after 7 days. An app that was removed with its data kept starts without earlier versions when it is installed again.

## Revocation

Entries and hops are answered from a leased snapshot of the current state ([fast calls](platform-2/fast-calls.md)). Disabling an app, removing an approval or distrusting an authority refuses the next hop of every generation. Undoing the change does not restore it: the generation remembers the epochs and the approval it was built from, so a new activation is needed.

A switch with `Cutover::Drain` lets calls on earlier generations finish. `Cutover::Revoke` also refuses every edge of an earlier generation that the new one does not contain unchanged. A generation that was pruned answers nothing.

## Grants

A grant is per scope, app, capability and optional exact resource, and denies by default. Only the names in `KNOWN_CAPABILITIES` can be granted or count; anything else is refused and shown as not supported, so a name that gains a meaning later never inherits an older approval. The named digest has to declare it in its manifest, and at lookup the member of the generation has to declare it too. Acting without a person needs a grant of `service-identity`. The host still applies the person's own rights.

## Backup

A backup holds the artifact blobs and every table of the graph. Epochs, pins and approval serials are plain columns, so a restore keeps them; the next serial of a scope is counted in the scope row and is never reused.

## Audit

Events go to `audit_events` with a `component.` action, in the transaction of the change. A refused hop is recorded at most once per hour for each scope, consumer and declared import.

## Server

The engine starts after boot, stops once on shutdown after running calls end and refuses to start again. The active generation is prepared at start and whenever a call finds that another one is active, so several server processes may share a database. A process never serves an outdated generation: while the active one cannot be prepared, calls answer 503, the reason is logged and shown on the plugin engine page, and preparation is tried again after 30 seconds.

A member the active generation already serves may stop fitting when the server is updated: it uses a platform function that changed or is gone. It is left out: it has no connections, calls to it and to it from other apps answer unavailable, its page in the administration says that it needs an update, and its data is kept. Everything else runs and other apps can be installed and updated. A package that is new or updated has to fit, and every refusal names the app.

Activation and rollback plan, prepare the exact planned generation, commit by revision and only then retire the previous one once its calls have ended.

Every entry call and every hop asks the core again: live membership, approval, account state, network zone rules for the app, and the disabled apps. A database error denies. Scope and tenant are `default`; identity and zone come from the verified session.

## Administration

The page App sources (`/admin/store`, tab Trust and permissions) is the only control. Its data are the Inertia prop `engine`, its actions Inertia visits that redirect back. Choosing versions puts `select=plugin:digest,...` in the address, and the server answers with the review: the bindings that are compatible, the plan and why it cannot be activated. Permissions and bindings are allowed one at a time before activation.

A change against an outdated revision comes back as `errors.revision`, a refused or unknown generation as `errors.generation`; nothing is applied. Revoking, switching an app off, distrusting a source, rolling back and an immediate cutover ask for confirmation first. Capabilities and interfaces the page does not know are shown by their raw name.

## HTTP ingress

`/plugins/{plugin}/api/{path}` calls `acloud:http/handler@1.0.0` (`crates/api/wit/acloud-http/handler.wit`) of an active app for a signed-in person. Requests from another site are refused, and the session and rate limits apply. The request body is at most 256 KiB, path and query at most 2048 bytes.

Only a fixed set of request headers and `x-plugin-*` reaches the app; cookies, authorization and CSRF headers never do. An app may set only content headers, `etag`, `last-modified`, `x-plugin-*` and a `location` inside its own path. Every answer carries a sandboxing content security policy, `nosniff` and `private, no-store`.

What an app may call on the platform is in `crates/platform/wit` and [capabilities](platform-2/capabilities.md).

## Tests

The browser spec needs a built server binary and frontend.

```sh
DATABASE_URL=postgresql://localhost/postgres cargo test --locked -p acloud-core --test component_activation
DATABASE_URL=postgresql://localhost/postgres cargo test --locked -p acloud --test suite component_http::
pnpm --dir server exec playwright test plugin-engine
```
