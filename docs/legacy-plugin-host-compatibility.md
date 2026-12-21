# Legacy plugin host compatibility

The legacy JSON host bridge receives plugin persistence, users and files
services instead of the aggregate application object. Its operation names,
payloads, results and authorization checks are unchanged.

The public Rust constructor `HostBridge::new(Cloud, ...)` remains a
compatibility adapter until the planned legacy host sunset. It forwards only
the three required services and does not retain `Cloud`. The plugin manager
uses the internal service-only constructor directly.

The legacy `links.upsert` handler still accepts `projects:write` as a
compatibility alias for `entities:link`. The shipped signed GitHub for
Projects plugin declares `projects:write` but not `entities:link`. Keep the
alias until a trusted replacement package declares the narrower capability,
installations have an explicit grant migration or re-approval path, and the
existing supported versions have been retired. Do not silently add an
`entities:link` grant for an older installation. This alias is not a contract
for new component interfaces.
