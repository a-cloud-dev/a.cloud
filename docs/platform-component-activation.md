# Component binding graph

`crates/core` stores signed component artifacts, operator approvals, immutable
deployment generations, capability grants and their audit trail. It does not
load or run a component. The broker, workload reuse and the invocation context
of `docs/platform-2/architecture.md` are not part of this crate.

## Scope

a.cloud has no tenant concept. Approvals, generations, grants, the revision and
the active pointer are keyed by a `scope` string; `default` is the one the host
uses. Artifacts, signing authorities and plugin enablement are instance-wide.
Nothing administers scopes: a scope exists once something is written to it.

## Artifacts

An artifact is content addressed, immutable and signed by a trusted authority.
The host verifies the signature, inspects the real component types and stages
the digest with its manifest, its versioned imports (required or optional) and
its exports. Core trusts that list; it does not read the component.

The first staged artifact pins a plugin id to its signing authority, in the
database as well as in code. Another authority is refused with
`ComponentError::ForeignPublisher`, so it cannot inherit grants or approvals.
Publisher transfer and authority key rotation are not supported. Deleting a
plugin removes its grants and approvals together with the pin.

## Resolution

`resolve_components` is pure. A candidate set holds one digest per plugin. An
import binds to the one approved provider in the set that exports the same
interface with the same major version (same minor for 0.x) and at least the
imported version. Every 0.0.z is compatible with itself only. Pre-releases match only themselves. Required imports without a
binding fail; optional ones without an approval stay unbound; an approved
provider with no acceptable version fails either way. Cycles, ambiguity and the
limits `MAX_COMPONENT_NODES`, `MAX_COMPONENT_EDGES` and `MAX_COMPONENT_DEPTH`
are errors. The order lists providers before consumers.

## Activation and rollback

The host plans outside a transaction, type checks and prepares the workloads,
then activates with the revision it saw. Activation locks the scope, the
plugins and the authorities in that order, resolves again and writes the new
generation and the active pointer in one transaction. Approval changes and
activations move the revision. Any failure leaves the earlier generation
active. Rollback writes the members and edges of a retained generation as a new
generation and fails if one of its approvals, a signature trust or a plugin is
gone. The active generation and `KEPT_EARLIER_GENERATIONS` before it are kept.
A plugin with an artifact in a retained generation cannot be deleted.

## Revocation

`component_hop`, `live_component` and `component_capability` read current state
on every call. Disabling a plugin, removing an approval or distrusting an
authority refuses the next hop of every generation. Undoing the change does not
restore it: the generation remembers the plugin and authority epochs and the
approval it was built from, so a new activation is needed.

A switch with `Cutover::Drain` lets calls on earlier generations finish.
`Cutover::Revoke` also refuses every edge of an earlier generation that the new
one does not contain unchanged. A generation that was pruned answers nothing.

## Grants

A grant is per scope, plugin, capability and optional exact resource, and
denies by default. The named digest has to declare it in `capabilities.scopes`,
or for `http` in `capabilities.http`, and at lookup the member of the
generation has to declare it too. Acting without a user needs a grant of
`service-identity`. The host still applies the user's own permissions.

## Backup

A backup holds the artifact blobs and every table of the graph. Epochs, pins and
approval serials are plain columns, so a restore keeps them; the next serial of a
scope is counted in the scope row and is never reused.

## Audit

Events go to `audit_events` with a `component.` action, in the transaction of
the change. A refused hop is recorded at most once per hour for each scope,
consumer and declared import. Disabling through the generic plugin store is not
recorded here.

## Tests

```sh
DATABASE_URL=postgresql://localhost/postgres cargo test --locked -p acloud-core --test component_activation
```
