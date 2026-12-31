# Platform 2.0 decisions

How the parts work together is in [architecture.md](architecture.md).

## ADR 001: Laravel owns ingress; wasmCloud is an embedded service

The runtime is [wasmCloud v2.14.1](https://github.com/wasmCloud/wasmCloud/releases/tag/v2.14.1) as the library `wash-runtime` (Apache-2.0), with default integrations disabled and only the interfaces a feature needs. Its [workspace](https://github.com/wasmCloud/wasmCloud/blob/v2.14.1/Cargo.toml) uses Wasmtime 48, which is the only Wasmtime in the server.

Laravel is the only production HTTP ingress; the embedded host has no listener. The server itself opens the ports of permanent parts, see [service interface](service-interface.md). Arbitrary invocation through private upstream linked-call helpers is not an API guarantee. Memory, fuel, deadline, cancellation, reload and cleanup are each proven by their own test: a test that proves linking proves none of them.

## ADR 002: Explicit bindings, a broker and narrow WIT capabilities

Plugins do not link to each other directly. Every business import is bound to the broker, which authorizes each call as described in [architecture.md](architecture.md). Old plugin interfaces are replaced, not supported: no compatibility adapter, JSON bridge or downgrade path is kept.

Give resources a provider namespace and tenant scope, and never treat identifiers as authorization. Store deployment bindings outside ACPKG. A binding is an operator-approved tuple of tenant, consuming package, versioned imported interface, provider identity and artifact digest. Resolve required and optional imports, type mismatches and cycles at activation; don't silently replace elected providers. Confirm that actual exports match declared metadata.

Host context conveys plugin, tenant and user or scoped service identity. Guest input is not a credential. Enforce both the caller's granted capability and the provider's resource policy; default deny, audit refusals, bound per-tenant concurrency and resources, and revoke bindings without requiring a reinstall. The runtime has no ambient database, filesystem, network or secrets access. Elevated native providers are tightly trusted and untrusted native code stays out of process. Remote links require authenticated workload identity and encrypted transport using existing implementation standards, not new cryptography. Protect frontend sessions with the isolated bridge and allowlisted declarative contributions.

## ADR 003: Registry distributes; the customer owns placement

a.cloud loads and supervises its apps itself, inside the server. A workload outside it is deployed and supervised by the operator's system; a.cloud would manage only its approved identity, authorization, health and routing. A single owner of the desired state per workload keeps two reconcilers from controlling replicas. No Docker socket or Kubernetes admin rights by default. Binding outside workloads is not built.

Current deployment: [the Compose file](../../deploy/compose.yml) publishes the web on loopback; the [Traefik overlay](../../deploy/compose.traefik.yml) uses a private upstream. Allow only the address ranges of the real proxy, block direct access to the upstream, and strip untrusted forwarding and zone headers before the trusted ones are set.

## ADR 004: Vendored nkeys until async-nats moves

Without the patch RUSTSEC-2026-0620 would reach the server through `wash-runtime` and the event bus of `crates/core`, `async-nats` 0.49.1, `nkeys` 0.4.5, `ed25519-dalek` 2 and `curve25519-dalek` 4. `async-nats` requires `nkeys ^0.4`, and its fix (nats.rs pull request 1713) is not released. `[patch.crates-io]` replaces `nkeys` with the library of upstream 0.6.0, numbered 0.4.6, in [vendor/nkeys](../../vendor/nkeys/README.md), which records the archive checksum and every change. No advisory is ignored. Remove the copy and the patch once a released `async-nats` requires `nkeys >= 0.5`.
