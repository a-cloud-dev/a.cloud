# a.cloud Platform 2.0 architecture

a.cloud is a neutral application platform. Projects, Calendar, Mail or an infrastructure console are plugins. The core knows no business type of any of them. There are no production deployments, so old plugin interfaces are replaced, not supported.

This page states the target. The state column in the last section says what exists.

## One plugin, one workload

Laravel Rust owns the process, HTTP ingress, sessions and shutdown. It embeds one wasmCloud host (`wash-runtime`) without a listener, scheduler or message broker.

Every active plugin artifact runs as its own workload, identified by its package digest. A workload is compiled and linked once per artifact and reused until its generation ends. Every invocation gets a fresh store with its own memory, fuel and deadline, so no guest state passes between users.

## The broker binds every business import

wasmCloud can link components of one workload directly. That path is not used between plugins: the host does not see such a call, cannot authorize it, and a provider would act without knowing who asked.

Instead each versioned import that is not a platform or WASI interface is bound to the broker at link time. The broker is generic. It reads the function types from the component itself and passes component values, so an interface unknown when the core was built needs no change in the core. For every call it

1. takes the caller from the host side invocation context, never from guest input,
2. resolves the provider from the active generation,
3. checks user, tenant, zone, grant, trust and digest against the current state,
4. runs the provider in a store of its own with the remaining budget of the whole call chain,
5. records an audit event.

Only plain values cross a plugin boundary. Resources, streams and futures are refused at admission.

## Authority does not travel

An invocation context holds the user or service identity, tenant, zone, the calling plugin, the chain of plugins before it, the remaining budget and the activation generation.

- A provider called by another plugin acts for the original user, with its own grants, and never with more than the user may do.
- A function that returns the platform's `error` type answers `unavailable` or `denied` when its provider is missing or refused. Other functions end the request.
- A caller does not gain the grants of its provider. A provider does not gain the grants of its caller.
- A plugin acts without a user only as a service identity it was granted explicitly.
- Default is deny. An import without an approved binding fails activation if required and returns a typed error if optional.

## Bindings are a graph, activated as a whole

A deployment generation is an immutable set of artifacts and edges (consumer digest, interface, provider digest). An operator approves edges, or a workspace declares them. Activation resolves the full graph, checks the real component types on both sides, rejects missing or ambiguous providers and cycles, prepares all workloads, and then switches the generation in one transaction with a compare and swap. A failure before the switch leaves the previous generation serving. Rollback activates an earlier generation under current trust rules.

Disabling a plugin, removing a grant or distrusting an authority takes effect at the next hop of running calls, not at the next activation.

## Platform capabilities

The core offers only general interfaces under `acloud:platform`: identity, authorization, scoped data, blobs, secrets, events, jobs, notifications, search, outbound HTTP, configuration, logging and UI extension points. Each needs a grant and is scoped to tenant and plugin. A plugin owns and publishes its own business interfaces.

## What stays native

Office engines, PDF, rendering, mail protocols, Matrix and media services stay native or sandboxed child processes. They become providers behind the same broker and get the same checks.

## Placement

A binding names where its provider runs: embedded, or an authenticated remote node. Remote calls use the same broker checks before they leave and on arrival. Cloud specific code does not belong in the core.

## State

| Part | State |
| --- | --- |
| Signed component admission, versioned generations, graph activation and rollback | Implemented, always built in |
| Broker, reused workloads, invocation context, HTTP ingress | Implemented, always built in |
| Administration page for the engine | Implemented |
| Platform capabilities as WIT | `identity`, `authorization`, `sql`, `transactions`, `config`, `log`, `events`, `jobs`, `notifications`, `directory`, `search`, `live`, `blobs`, `secrets`, `http-client` and `files` are built |
| Remote placement | Not implemented |
| Removal of the JSON host in `crates/plugins` | Done |
