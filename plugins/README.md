# Develop a plugin

Forms, GitHub Projects and Paperless sources live in [a-cloud-dev/plugins](https://github.com/a-cloud-dev/plugins). Build and edit plugins in that checkout. To run the core's plugin integration tests, first materialize the pinned native suite and offline test fixtures from the core root:

```sh
python3 scripts/suite_plugins.py --test-fixtures
```

The preparation command fetches the commits in the lock files. Individual tests read only the generated fixtures and do not fetch package sources.

```sh
acloud-plugin dev ../plugins/plugins/forms
```

Or scaffold a plugin in a fresh directory and start the watcher.

```sh
cargo plugin init plugins/my-plugin --id my-plugin --name "My Plugin"
cargo plugin dev plugins/my-plugin
```

The first invocation builds the CLI with the server runtime disabled. It needs Rust and a C toolchain for zstd. Subsequent saves reuse the running CLI. You can edit one plugin without starting PostgreSQL, building the web app or compiling Wasmtime.

## What happens on save

The watcher checks the modification time and size of files every 200 ms. It watches `plugin.toml`, `assets/` and either `plugin.wat` or `plugin.wasm`. Use regular files. For compiled plugins, run your language's compiler separately and have it write `plugin.wasm`. Keep just one of the two module files in the plugin directory.

The CLI assembles WAT, checks the package and validates the WebAssembly binary. A successful build replaces `target/dev.acpkg` and its detached signature `target/dev.acpkg.sig` inside the plugin directory. If a build fails, the previous package stays in place. Correct the error and save again. Stop the watcher with Ctrl+C.

a.cloud installs only packages signed by a trusted key. The watcher creates a development key once in `target/dev-signing.key` and prints its public key. On a local test instance, open **Admin → Plugin Store → Registries** and add a registry with that public key (the index URL is only used by **Sync**, so any local address will do). Then upload `target/dev.acpkg` with the content of `target/dev.acpkg.sig` as its signature. Never trust a development key on a server that holds real data. The watcher does not install plugins or check host-specific imports and exports. For distribution, see [signed builds](../docs/plugin-registry.md).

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
