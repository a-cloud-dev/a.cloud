# Publishing a signed plugin registry

A plugin registry is a static HTTPS directory serving signed `.acpkg` archives alongside `index.json` and `index.json.sig` (detached hex-encoded Ed25519 signature).

The [official catalog](https://github.com/a-cloud-dev/registry) is hosted and maintained separately from a.cloud. The application contains the consumer, trust checks and CLI, not a local mirror. The index contract used by this release is implemented in [the registry client](../crates/plugins/src/registry.rs). For local iteration, use [the plugin watcher](../plugins/README.md).

## Build and Publish

```bash
cargo plugin keygen --out ./registry-keys

mkdir -p ./dist/packages
cargo plugin build /path/to/your/plugin \
  --out ./dist/packages/your-plugin-1.0.0.acpkg \
  --key ./registry-keys/signing.key

cargo plugin publish ./dist/packages \
  --out ./dist/index.json \
  --base-url "https://plugins.example.com/packages" \
  --name "Corporate Plugins" \
  --key ./registry-keys/signing.key
```

## Trust in a.cloud Admin Store

1. Open `/admin/store` from the `admin` or `vpn` network zone.
2. Add the registry URL (`https://plugins.example.com/index.json`) and paste the 64-char hex Ed25519 public key from `registry-keys/public.key`.
3. Every `.acpkg` install verifies SHA-256 and Ed25519 signature before storing the package in the blob store and compiling its WASM module into the on-disk AOT cache.

An archive can also be uploaded by hand: choose the `.acpkg` file and paste its detached signature (the content of the `.sig` file that `cargo plugin build --key` writes). The signature must match the public key of a registry that is already configured; the upload never accepts a key of its own.

No package is installed without a valid Ed25519 signature. A registry without a public key cannot be added, synced or installed from.
