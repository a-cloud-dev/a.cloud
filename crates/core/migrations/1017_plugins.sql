CREATE TABLE IF NOT EXISTS plugin_registries (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    url TEXT NOT NULL,
    public_key_ed25519 TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    etag TEXT NOT NULL DEFAULT '',
    cached_index_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    synced_at BIGINT
);

CREATE TABLE IF NOT EXISTS plugins (
    id TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    source_registry_id TEXT REFERENCES plugin_registries(id) ON DELETE SET NULL,
    runtime TEXT NOT NULL CHECK (runtime IN ('wasm', 'http', 'builtin')),
    manifest_json JSONB NOT NULL,
    package_blob_hash TEXT NOT NULL DEFAULT '',
    package_sha256 TEXT NOT NULL DEFAULT '',
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled', 'error')),
    last_error TEXT,
    installed_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    installed_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
