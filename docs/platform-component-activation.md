# Component binding persistence

This core repository is not connected to the Laravel host, package upload,
legacy invocation, or any running deployment. It extends the existing
`plugins` identity table; it does not create another plugin registry.
Installation of a component identity through this repository starts disabled.
The operator can express enablement intent before activation. Neither an
enabled flag nor a plugin's generic status establishes a ready binding. A
consumer with no verified active selection cannot dispatch through this
repository. A standalone provider has no incoming binding requirement here;
a future host or Store must establish its workload-specific readiness
separately rather than equate readiness with enablement.
The historical artifact rows hold content-addressed package digests and blob
references, not the package bytes or a session credential. Legacy identities
cannot be replaced with component identities, or vice versa, by an upsert.

The operator/host layer must verify the signed package against an independently
configured trust root before staging. Persist only bytes already secured in
the blob store. An authority ID names that configured trust decision, not a
key asserted by an archive. Use a new authority ID when replacing a key.
Before approving a binding, compile and inspect the actual selected digest
pair and exact interface, check policy and validate the workload graph.
Database equality on an interface name is not a WIT type check. The Rust
structs are storage inputs for trusted host code, not proof objects or
externally authorized commands.

Activation resolves the exact approved digest pair, rejects disabled
identities and untrusted authorities, and uses the caller's observed consumer
revision as a compare-and-swap. It takes the identity locks ordered by ID and
holds the relevant approval and authority rows during commit. Approval changes
invalidate stale revisions; removing an approval removes the selected edge.
Lifecycle and trust generation snapshots prevent disable/re-enable and
distrust/retrust from silently restoring stale selections. Historical approved
artifacts permit rollback by a fresh activation under current checks.

The core lookup sees only currently selected database state at statement
snapshot time. It is not a lease; an already returned result or running
invocation is not cancelled by revocation. The host must reread selection at
dispatch, apply current actor/tenant/resource permissions, check bytes against
pinned digests and independently enforce execution limits. Database identity
scope is one a.cloud installation; this migration introduces no cross-tenant
deployment or service-to-service trust protocol. There are no new production
callers, network listeners, or runtime dependencies in this step.

Run the repository conformance tests against disposable PostgreSQL with a
database role permitted to create databases:

```sh
DATABASE_URL=postgresql://localhost/postgres cargo test --locked -p acloud-core --test component_activation
```
