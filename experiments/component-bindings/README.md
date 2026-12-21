# Experimental component binding validation

The input is an operator-owned exact binding plus inventory from a trusted
artifact verifier and component type inspector, not guest-provided data.
A digest is an already-verified immutable artifact identity, not a hash or
signature implementation in this experiment. Shape equality assumes the same
canonical normalization on both sides; a manifest string is not a type witness.
Only explicit same-tenant bindings for exact release versions are supported.
This is configuration preflight: success is not authorization or activation
and it is not wired into the production host or the embedded-runtime canary.
Runtime policy still needs to check live caller, tenant, grant and provider
resource access at invocation.

`cargo test --locked --manifest-path experiments/component-bindings/Cargo.toml`
