# a.cloud Signed Plugin Registry

A plugin registry is a static HTTPS directory serving signed `.acpkg` archives alongside `index.json` and `index.json.sig` (detached hex-encoded Ed25519 signature).

## Build and Publish

```bash
cargo run -p acloud-plugins --bin acloud-plugin -- keygen --out ./registry-keys

mkdir -p ./dist/packages
for dir in plugins/paperless-ngx plugins/github-projects plugins/forms; do
  id=$(basename "$dir")
  cargo run -p acloud-plugins --bin acloud-plugin -- build "$dir" \
    --out "./dist/packages/${id}-1.0.0.acpkg" \
    --key ./registry-keys/signing.key
done

cargo run -p acloud-plugins --bin acloud-plugin -- publish ./dist/packages \
  --out ./dist/index.json \
  --base-url "https://plugins.example.com/packages" \
  --name "Corporate Plugins" \
  --key ./registry-keys/signing.key
```

## Trust in a.cloud Admin Store

1. Open `/admin/store` from the `admin` or `vpn` network zone.
2. Add the registry URL (`https://plugins.example.com/index.json`) and paste the 64-char hex Ed25519 public key from `registry-keys/public.key`.
3. Every `.acpkg` install verifies SHA-256 and Ed25519 signature before storing the package in the blob store and compiling its WASM module into the on-disk AOT cache.
