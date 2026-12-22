# Platform 2.0 decisions

Status: accepted. [architecture.md](architecture.md) states the target and what exists.

## ADR 001: Laravel owns ingress; wasmCloud is an embedded service

The runtime is [wasmCloud v2.14.0](https://github.com/wasmCloud/wasmCloud/releases/tag/v2.14.0) as the library [wash-runtime](https://github.com/wasmCloud/wasmCloud/blob/v2.14.0/crates/wash-runtime/Cargo.toml) (Apache-2.0), with default integrations disabled and only the interfaces a feature needs. Its [workspace](https://github.com/wasmCloud/wasmCloud/blob/v2.14.0/Cargo.toml) uses Wasmtime 48, while the JSON host in `crates/plugins` uses Wasmtime 51. Neither version appears in the other's API types, and removing the JSON host leaves one.

Laravel is the only production HTTP ingress; the embedded host has no listener. Arbitrary invocation through private upstream linked-call helpers is not an API guarantee. Memory, fuel, deadline, cancellation, reload and cleanup are each proven by their own test: a test that proves linking proves none of them.

## ADR 002: Explicit bindings, a broker and narrow WIT capabilities

Plugins do not link to each other directly. Every business import is bound to the broker, which authorizes each call as described in [architecture.md](architecture.md). Old plugin interfaces are replaced, not supported: there is no production deployment, so no compatibility adapter, JSON bridge or downgrade path is kept.

Give resources a provider namespace and tenant scope, and never treat identifiers as authorization. Store deployment bindings outside ACPKG. A binding is an operator-approved tuple of tenant, consuming package, versioned imported interface, provider identity and artifact digest. Resolve required and optional imports, type mismatches and cycles at activation; don't silently replace elected providers. Confirm that actual exports match declared metadata.

Host context conveys plugin, tenant and user or scoped service identity. Guest input is not a credential. Enforce both the caller's granted capability and the provider's resource policy; default deny, audit decisions, bound per-tenant concurrency and resources, and revoke bindings without requiring a reinstall. The runtime has no ambient database, filesystem, network or secrets access. Elevated native providers are tightly trusted and untrusted native code stays out of process. Remote links require authenticated workload identity and encrypted transport using existing implementation standards, not new cryptography. Protect frontend sessions with the isolated bridge and allowlisted declarative contributions.

Rollout gate: use two valid tenants and checked ACLs; verify correct authorized calls, a missing or disabled provider, a revoked capability, access denied for a principal without access, and the exact owner and tenant on events. Add typed faults, resource ceilings and observability independent of the UI.

## ADR 003: Registry distributes; the customer owns placement

Name two owners. Internal workloads are loaded and supervised by a.cloud in standalone. External workloads are deployed and supervised by the customer's system; a.cloud manages approved identity/binding, authorization, health and routing only. A single desired-state owner per workload prevents two reconcilers controlling replicas. No Docker socket or Kubernetes admin privileges by default.

| Placement | Runtime and routing |
|---|---|
| Standalone Docker / bare metal | Laravel plus embedded components in one service. No scheduler, Kubernetes or external broker required. Customer reverse proxy forwards HTTP(S); the deployment opts into native listeners. |
| Compose / Swarm | Keep HTTP routing explicit; optional native workers/protocol services use their own declared listener addresses, ports and credentials. Configure compatible health checks and timeouts. |
| Kubernetes / Terraform / GitOps | External owner manages secrets/identity provisioning, Service/Ingress or TCP/UDP load balancers and rollout. Core discovers only authenticated, registered workloads and approves bindings. |
| External edge workloads | Bind only compatible HTTP/event capabilities. An edge HTTP worker is not an IMAP listener, an SMTP submission server or a TURN relay. |

SMTP, submission, IMAP and TURN are not HTTP. Operators own routing, TLS/certificates and DNS/MX/SRV as applicable; route TCP and TURN UDP to explicit opt-in endpoints. Core can expose a registration and management API for desired bindings, not a provider-specific deployment tool. This milestone does not implement a Kubernetes operator, Terraform provider or edge deployment provider.

Current deployment checks: [base Compose](../../deploy/compose.yml) publishes web on loopback; the [Traefik overlay](../../deploy/compose.traefik.yml) uses a private upstream. Allow only actual ingress proxy ranges, block direct upstream ingress, and strip untrusted forwarding and zone headers before trusted injection. Native mail runs via the separate mail profile and mounts certificates. The default published TCP ports are 25, 587, 465, 143 and 993. For [LiveKit](../../deploy/compose.calls.yml), the supported setup proxies HTTP/WebSocket signalling and separately exposes ICE/RTC (7881 TCP, 7882 UDP) and TURN (3478 UDP). Existing enterprise Compose web roles and Helm HTTP Services do not turn on the native listeners. Do not assume the stock mail listener interprets PROXY protocol, or that TURN/TLS is deployed by default.

Validate from outside the deployment: HTTPS status and authenticated route, WebSocket upgrade, blocked direct backend access, SMTP and IMAP STARTTLS and implicit TLS where enabled, and a real call with a relay ICE candidate. Loopback health does not prove public delivery or UDP reachability.

## ADR 004: Vendored nkeys until async-nats moves

RUSTSEC-2026-0620 reaches the server through `wash-runtime`, `async-nats` 0.49.1, `nkeys` 0.4.5, `ed25519-dalek` 2 and `curve25519-dalek` 4. `async-nats` requires `nkeys ^0.4`, and its fix (nats.rs pull request 1713) is not released. `[patch.crates-io]` replaces `nkeys` with the library of upstream 0.6.0, numbered 0.4.6, in [vendor/nkeys](../../vendor/nkeys/README.md), which records the archive checksum and every change. No advisory is ignored. Remove the copy and the patch once a released `async-nats` requires `nkeys >= 0.5`.

## Release gates

| Gate | Required evidence before making the runtime production-ready |
|---|---|
| One Wasmtime installation | The server dependency graph resolves to one Wasmtime version. The runtime stays behind its feature while the JSON host still adds a second one. |
| Real WIT types | Inspect imports and exports on verified compiled artifacts and exercise the real typed linker as the final compatibility check. Matching manifest strings are not a type proof. A precisely named but incompatible component must fail admission without replacing the active digest. |
| Per-call authorization | For every exported invocation and host import, re-evaluate the live caller, tenant, capability, provider resource policy and zone. Test revocation and disable after linking and overlapping authorized and unauthorized calls. Never reuse store authorization for another request. |
| Independent plugin installation | Load a signed provider and a separately signed consumer through the normal install lifecycle, not as one package or a handcrafted joint submission. Test either installation order, missing and deactivated providers, independent compatible updates, rejected incompatible updates, preserving a working digest, and consumer cleanup on removal. |
| Hard resource enforcement | Demonstrate the enforced execution budget, cancellation of already dispatched work and isolated memory limits in tests that verify actual cessation and reclamation. An advertised CPU field or a timeout on the caller's wait does not pass. Measure cold, warm and concurrent behaviour as recorded in [baseline.md](baseline.md). |
| Laravel only | Authenticated traffic enters through Laravel Rust; no second production HTTP listener. Run a deployed standalone integration test without extra orchestration. |
