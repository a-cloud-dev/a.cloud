INSERT INTO plugin_registries (
    id,
    name,
    url,
    public_key_ed25519,
    enabled,
    etag,
    cached_index_json,
    synced_at
)
VALUES (
    'official',
    'a.cloud Official Registry',
    'https://raw.githubusercontent.com/a-cloud-dev/registry/main/index.json',
    '4fbe307623e688eea1a533d7ec78e674064e54e0e3ce5c3a33103e1392fcad57',
    TRUE,
    '',
    '[]'::jsonb,
    NULL
)
ON CONFLICT (id) DO NOTHING;
