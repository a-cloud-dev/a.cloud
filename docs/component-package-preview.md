# Signed Component package admission preview

`acloud-plugins` exposes the explicit `verify_component_package` API only with the opt-in `component-preview` feature. Normal package parsing and PluginManager installation still reject the new runtime kind. An accepted preview is not an installed or activated plugin.

The caller supplies an expected digest and a trusted publisher key from the existing registry trust boundary, plus the detached signature. Do not trust a key, expected digest, or approval described only by the submitted package. The verifier checks the ordinary ACPKG limits and the existing checksum and signature before extracting a component. A Component Model entry must be explicitly named in the manifest, match one unambiguous archive file, and be a valid compiled component.

This is authentication and structural admission only. Runtime compatibility still requires checking real imported and exported component types and linking against the chosen provider. Activation, per-invocation authorization, execution limits and installation persistence are separate gates.

```sh
cargo test --locked -p acloud-plugins --no-default-features
cargo test --locked -p acloud-plugins --no-default-features --features component-preview
```
