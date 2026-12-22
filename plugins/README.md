# Develop a plugin

Plugin sources live in [a-cloud-dev/plugins](https://github.com/a-cloud-dev/plugins). a.cloud runs plugins that are WebAssembly components; packages in the older formats are refused.

The `acloud-plugin` CLI creates a signing key, packs a plugin folder, verifies a package and writes a signed registry index. Install it from the a.cloud checkout.

```sh
cargo install --locked --debug --path crates/plugins --no-default-features --bin acloud-plugin
```

See [signed builds](../docs/plugin-registry.md) for publishing to a registry.

## Check the CLI in isolation

```sh
cargo test --locked -p acloud-plugins --no-default-features
```
