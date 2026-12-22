CREATE TABLE plugin_component_pages (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    manifest_json jsonb NOT NULL CHECK (jsonb_typeof(manifest_json) = 'object'),
    bundle bytea NOT NULL CHECK (octet_length(bundle) <= 4194304),
    bundle_digest text NOT NULL CHECK (bundle_digest ~ '^[0-9a-f]{64}$'),
    PRIMARY KEY (plugin_id, digest),
    FOREIGN KEY (plugin_id, digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE
);
