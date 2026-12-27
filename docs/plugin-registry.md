# Publishing a signed plugin registry

A plugin registry is a static HTTPS directory serving signed `.acpkg` archives alongside `index.json` and `index.json.sig` (detached hex-encoded Ed25519 signature).

The [official catalog](https://github.com/a-cloud-dev/registry) is hosted and maintained separately from a.cloud. The application contains the consumer, trust checks and CLI, not a local mirror. The index contract used by this release is implemented in [the registry client](../crates/plugins/src/registry.rs). For the command line tool, see [plugins](../plugins/README.md).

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
3. Every install verifies SHA-256 and the Ed25519 signature of the package before its component is stored and compiled. Packages in the old WebAssembly and HTTP formats are refused.

A registry that moved is added again with its name, its new address and the same key. It keeps its trust and whether it is switched on, and offers nothing until the new address has answered. A name that belongs to another key is refused.

No package is installed without a valid Ed25519 signature. A registry without a public key cannot be added, synced or installed from.
