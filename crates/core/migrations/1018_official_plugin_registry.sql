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
    '90afb4374dd38b3ed5500b91734aa7bd3e194303f599b1e01a478bb54ea22c3c',
    TRUE,
    '',
    '[]'::jsonb,
    NULL
)
ON CONFLICT (id) DO NOTHING;
