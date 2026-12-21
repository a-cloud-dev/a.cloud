# Develop a plugin

The runtime and CLI live in this repository. Maintained extension source belongs in the [plugins repository](https://github.com/a-cloud-dev/plugins); the published catalog and package artifacts belong in the [registry repository](https://github.com/a-cloud-dev/registry). The source fixtures and native dependency pins below remain until their build and test paths have migrated.

From the a.cloud checkout, start with an existing plugin.

```sh
cargo plugin dev plugins/forms
```

Or scaffold a plugin in a fresh directory and start the watcher.

```sh
cargo plugin init plugins/my-plugin --id my-plugin --name "My Plugin"
cargo plugin dev plugins/my-plugin
```

The first invocation builds the CLI with the server runtime disabled. It needs Rust and a C toolchain for zstd. Subsequent saves reuse the running CLI. You can edit one plugin without starting PostgreSQL, building the web app or compiling Wasmtime.

## What happens on save

The watcher checks the modification time and size of files every 200 ms. It watches `plugin.toml`, `assets/` and either `plugin.wat` or `plugin.wasm`. Use regular files. For compiled plugins, run your language's compiler separately and have it write `plugin.wasm`. Keep just one of the two module files in the plugin directory.

The CLI assembles WAT, checks the package and validates the WebAssembly binary. A successful build replaces `target/dev.acpkg` inside the plugin directory. If a build fails, the previous package stays in place. Correct the error and save again. Stop the watcher with Ctrl+C.

Development packages are unsigned. To run one, upload it to **Admin → Plugin Store** on a local test instance. The watcher does not install plugins or check host-specific imports and exports. For distribution, see [signed builds](../docs/plugin-registry.md).

## Work from another repository

Install the CLI once from the a.cloud checkout.

```sh
cargo install --locked --debug --path crates/plugins --no-default-features --bin acloud-plugin
```

With Cargo's bin directory on your PATH, run `acloud-plugin dev <plugin-directory>` from any checkout. Reinstall when you want a newer SDK.

## Check the SDK in isolation

```sh
cargo test --locked -p acloud-plugins --no-default-features
```
