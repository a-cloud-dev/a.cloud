# Platform 2.0 decisions

Status: accepted for isolated experiments; no production defaults change.

## ADR 001: Laravel owns ingress; wasmCloud is an embedded service

Pin the first experiment to [wasmCloud v2.14.0](https://github.com/wasmCloud/wasmCloud/releases/tag/v2.14.0). Its [workspace](https://github.com/wasmCloud/wasmCloud/blob/v2.14.0/Cargo.toml) uses Wasmtime 48 and its [wash-runtime manifest](https://github.com/wasmCloud/wasmCloud/blob/v2.14.0/crates/wash-runtime/Cargo.toml) offers an Apache-2.0 runtime library. Current a.cloud plugins use Wasmtime 51. Keep both out of each other's API types; no downgrade or second production host. Start the experiment with default integrations disabled and only the interfaces required for the selected test. Measure the build/binary impact and converge versions or reject the dual-runtime deployment before making this default.

Use the upstream-supported same-workload linking and trigger surface for the first canary. Arbitrary invocation via private upstream linked-call helpers is not an API guarantee. An ephemeral loopback listener may drive an integration test, but Laravel remains the production HTTP ingress. Runtime caching, pooling, memory/CPU/fuel limits, cancellation, reload and cleanup need observed parity before replacing the old path. An experiment that verifies component linking does not verify these independently.

## ADR 002: Explicit bindings and narrow WIT capabilities

Component contracts start experimental under `acloud:projects@0.1.x`; give resources a provider namespace and tenant scope, and never treat identifiers as authorization. Store deployment bindings outside ACPKG. A binding is an operator-approved tuple of tenant, consuming package, versioned imported interface, provider identity and artifact digest. Resolve required/optional imports, type mismatches and cycles at activation; don't silently replace elected providers. Confirm actual exports match declared metadata.

Host context conveys plugin, tenant and user or scoped service identity. Guest input is not a credential. Enforce both the caller's granted capability and the provider's resource policy; default deny, audit decisions, bound per-tenant concurrency and resources, and revoke bindings without requiring a reinstall. The runtime has no ambient database, filesystem, network or secrets access. Elevated native providers are tightly trusted and untrusted native code stays out-of-process. Remote links require authenticated workload identity and encrypted transport using existing implementation standards, not new cryptography. Protect frontend sessions via the existing isolated bridge and allowlisted declarative contributions.

Rollout gate: use two valid tenants and checked ACLs; verify correct authorized linkage, missing or disabled provider, revoked capability, access denied for a principal without access, and preserving exact owner/tenant on events. Add typed faults, resource ceilings and observability independent of UI. New packages must be explicitly opted in so older hosts reject unsupported runtime types; existing ACPKG/install behavior is unchanged.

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

## Release gates added during migration

| Gate | Required evidence before making the runtime production-ready |
|---|---|
| One Wasmtime installation | The production workspace resolves to one Wasmtime version in the server dependency graph. A pinned isolated experimental workspace is not a production dependency. Reject or postpone cutover if the upstream supported versions cannot converge without regressing the current path. |
| Real WIT types | Inspect imports and exports on verified compiled artifacts and exercise the real typed linker as the final compatibility check. Matching manifest strings are not a type proof. A precisely named but incompatible component must fail admission without replacing the active digest. |
| Per-call authorization | For every exported invocation and host import, re-evaluate the live caller, tenant, capability, provider resource policy and zone. Test revocation/disable after linking and overlapping authorized and unauthorized calls. Never reuse store authorization for another request. |
| Independent plugin installation | Load a signed provider and a separately signed consumer via the normal install lifecycle, not as one package or handcrafted joint submission. Test either installation order, missing/deactivated providers, independent compatible updates, rejected incompatible updates, preserving a working digest, and consumer cleanup on removal. An internal co-located execution group must not leak into package ownership. |
| Hard resource enforcement | Demonstrate enforced execution budget, cancellation of already-dispatched work, and isolated memory limits in tests that verify actual cessation and reclamation. An advertised CPU field or a timeout on the caller's wait does not pass. Measure cold/warm and concurrent behavior as recorded in the benchmark protocol. |
| Laravel only | Authenticated traffic enters through Laravel Rust; no second production HTTP listener. Run a deployed standalone integration test without extra orchestration. |

Current experiments demonstrate same-workload WIT linking and a typed no-listener callback through a fresh scoped store. They do not yet demonstrate independent installation, real Projects data, hard resource parity or Laravel adoption.

The verified v2.14 local component linker resolves imports from the components of one workload. The first independent-package trial will use separately verified and installed provider and consumer records, then assemble them into an internal generation-bound execution group. Changing one package rebuilds a candidate group without repackaging the other. Reject missing or ambiguous providers, verify real types before switching authority, keep a previously approved working generation on incompatible upgrade, and invalidate bindings before disable/removal; queued work does not retain authorization. Direct cross-workload automatic linking is not established by this design.
