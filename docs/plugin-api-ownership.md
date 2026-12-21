# Plugin-owned application contracts

Status: release requirement. The existing suite and the Projects experiments do not yet meet this requirement.

## Source and runtime ownership

The a.cloud Core owns generic Platform APIs, the runtime, IAM and capability checks, generic resource references, service discovery, artifact verification, linking, version negotiation and controlled UI extension infrastructure. It must not compile against the business models or public WIT of Projects, Calendar, Mail, Wiki or another app in the production graph. It does not contain app-specific route policies, schema logic, adapters or slot registries after those app slices migrate.

Each app owns its public WIT packages, implementation, extension-point declarations, versions, compatibility tests and changelog in its own package in [a-cloud-dev/plugins](https://github.com/a-cloud-dev/plugins). Business schemas and workflow migrations belong to that plugin; the platform exposes bounded storage and migration primitives, never an ambient shared PostgreSQL handle. First-party and third-party application components use the same public SDK, runtime admission, binding and authorization path. Business code does not become a built-in platform service to bypass the boundary.

Source separation alone is insufficient. Wiki and Projects currently enter the Core build through the suite source materializer; their new sources and native implementation might be physically external while running as compile-time parts of Core. New production app capabilities must load from separately installed artifacts without a Core source change, compile, or redeploy. The current checked-in Projects WIT canaries only demonstrate infrastructure and are not reference definitions for a published plugin. Use the canonical versioned read interface and implementation owned by the Projects plugin; a fixture or compiled Core adapter is not the shipped provider. Any surviving experiment must be unmistakably a test fixture and not a production dependency.

## Generic binding model

A signed, verified package declares versioned interface imports and exports, from which the host inspects the actual compiled component types. Names and version ranges are identifiers for discovery and selection, not proofs of compatibility. Compatibility is determined by the runtime type checker and matcher against the pinned provider digest. Operator-approved bindings, workload generations, identity and per-invocation permission checks remain platform responsibilities. The guest cannot nominate its actor, tenant, capability, or provider identity.

An extension point is similarly owned by a provider and declares a namespaced ID, explicit version, resource/context contract and allowed contribution forms. A consumer declares its requested target and version in its own package; the platform resolves it generically and applies the same live policy checks before discovery, rendering or action invocation. The host shell renders only supported primitives and safe references. A plugin cannot insert arbitrary DOM or receive another app's session token. App consumers decide how an owned slot is used; adding a new slot does not add a Core-dependent registry enum.

## Acceptance with an unchanged Core

1. Start one Core build. Record the exact executable digest, dependency graph and process generation. Core has no linked app-domain crate, app-owned static WIT bindings or per-app slot whitelist.
2. Build and verify an application provider and an unrelated consumer independently. Install them through the same public path used by third-party packages, with explicit scoped approvals, verified provenance and operator-selected bindings. Installing a consumer first does not grant anything or activate an unresolved dependency.
3. With the original Core still running, install an app package that introduces a *new* unrelated interface and extension point, then install a new consumer for them. The real compiled export serves a typed invocation, and the declared extension renders in its owner without an app-specific Core branch.
4. Verify the same behavior for first-party and third-party packages, plus denial after an approval is revoked or a provider disabled, refusal of incompatible signatures and payloads, and preservation of the prior approved digest on a failed upgrade. Version a compatible contract and a separately incompatible contract through the app packages; no Core rebuild, redeployment or permission escalation.
5. Check the same Core executable/process remains active, both business API implementations can be removed independently with their own upgrade/retention policy, workloads are deregistered, and no product release depends on a PoC-owned Projects WIT file. The runtime hard limit, cancellation, isolation and real end-to-end gates remain separate requirements.

## Single-runtime cutover

There is no production deployment that needs the experimental plugin ABI. The cutover may break legacy packages, manifests, SDK calls and application-internal schemas where necessary. Do not retain a legacy interpreter, JSON bridge, compatibility adapter, built-in application provider, or downgrade path to the old runtime. ACPKG admission, manifests, SDK, database lifecycle and catalog must agree on one versioned component model. Reject obsolete formats explicitly, without unsigned or implicit fallback.

Replace the full active plugin path together: signed independent installation, activation, typed linking, per-call authorization, resource bounds, cancellation, upgrade, disable, uninstall and data retention semantics. Embed wasmCloud behind the existing Laravel application ingress; do not introduce a second productive HTTP server or duplicate Wasmtime stack. Remove the old runtime, JSON ABI, packages and fixtures that target it, associated configuration and dependencies once the real replacement path passes. Do not delete user or test data implicitly during replacement.

Preserve useful product workflows, not their legacy implementation. Move or rework their tests to exercise the replacement path at equal or stronger coverage. Verify that clean builds and the default process use exactly one plugin execution path and that a current supported plugin release can be rolled back without reviving the legacy engine. The new public WIT/API starts with an explicit version and a documented evolution policy after the production-shaped acceptance checks pass.
