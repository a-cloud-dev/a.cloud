# Component staging transaction experiment

This test exercises an isolated PostgreSQL schema. It adds no core migration,
production route, package installer, runtime switch, or additional app registry.
Fixture `plugins` models the one existing plugin identity table with an explicit
`component` kind; a production rollout must extend that table and gate older
control-plane writers rather than create a second identity table. This fixture
never creates a legacy WASM or builtin record.

Receipts are synthetic opaque records at the output boundary of the existing
signed ACPKG admission API. They represent independently verified artifacts so
this test can isolate database behavior. It creates no signatures, does not
verify bytes or run a component, and does not prove production integration.
Exact interface equality stands in for Component Model type validation; the
existing runtime experiment covers compiled WIT compatibility separately.
Trust is passed into this fixture; production needs a durable trust revision
checked in the activation transaction and at invocation boundaries.

Use a disposable PostgreSQL database and a role allowed to create schemas:

```sh
python3 -m venv .venv
. .venv/bin/activate
pip install -r requirements.txt
STAGING_TEST_DATABASE_URL=postgresql://localhost/test_database python test_staging.py
```

The runner creates a randomly named schema and drops only that schema when done.
It checks persistence across connections and independent installations,
explicit digest-scoped approval, concurrent activation with one CAS winner,
incompatible upgrade preserving the current binding, compatible replacement,
rollback revalidation against current trust, and disable/re-enable and grant
revocation invalidation. It gates future selection, not work already in flight.

## Signed compiled fixtures

With both preview experiments present, run the signed smoke from the repository
root with the same disposable database and Python environment:

```sh
STAGING_TEST_DATABASE_URL=postgresql://localhost/test_database \
SIGNED_WIT_STAGING=1 experiments/embedded-runtime/smoke-types.sh
```

This opt-in path builds separate provider and consumer components. A test signs
their ACPKGs independently and verifies them against the fixture trust roots.
The existing Wasmtime type gate and component linker consume the exact bytes
returned by package verification. A third, signed provider with the same
interface name but a mismatched parameter type passes structural package
admission and must fail typed inspection. Only the matching receipts are staged
through distinct database connections; trust and digest-scoped activation are
tested and the incompatible digest is absent. The Python input is a private
test handoff from the shell, not a production or guest-controlled trust API.
