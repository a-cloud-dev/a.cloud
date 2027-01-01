CREATE TABLE plugin_author_keys (
    plugin_id TEXT NOT NULL REFERENCES plugin_data_owners(plugin_id) ON DELETE CASCADE,
    author_key TEXT NOT NULL CHECK (author_key ~ '^[0-9a-f]{64}$'),
    since BIGINT NOT NULL,
    left_at BIGINT,
    PRIMARY KEY (plugin_id, author_key)
);

CREATE UNIQUE INDEX plugin_author_keys_current ON plugin_author_keys (plugin_id) WHERE left_at IS NULL;

CREATE TABLE plugin_author_replacements (
    registry_id TEXT NOT NULL REFERENCES plugin_registries(id) ON DELETE CASCADE,
    plugin_id TEXT NOT NULL,
    from_key TEXT NOT NULL,
    to_key TEXT NOT NULL,
    PRIMARY KEY (registry_id, plugin_id, from_key)
);

CREATE TABLE plugin_author_answers (
    plugin_id TEXT NOT NULL REFERENCES plugin_data_owners(plugin_id) ON DELETE CASCADE,
    from_key TEXT NOT NULL,
    to_key TEXT NOT NULL,
    asked_at BIGINT NOT NULL,
    is_accepted BOOLEAN,
    answered_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    PRIMARY KEY (plugin_id, from_key, to_key)
);

CREATE INDEX plugin_author_answers_answered_by
    ON plugin_author_answers (answered_by) WHERE answered_by IS NOT NULL;

CREATE VIEW plugin_author_questions AS
SELECT DISTINCT ON (r.plugin_id)
    r.plugin_id, r.registry_id, s.name AS registry, r.from_key, r.to_key,
    p.id IS NOT NULL AS is_installed, COALESCE(p.manifest_json ->> 'name', d.name) AS name,
    COALESCE(NOT a.is_accepted, false) AS is_declined
FROM plugin_author_replacements r
JOIN plugin_registries s ON s.id = r.registry_id
JOIN plugin_data_owners d ON d.plugin_id = r.plugin_id
JOIN plugin_author_keys k ON (k.plugin_id, k.author_key) = (r.plugin_id, r.from_key) AND k.left_at IS NULL
LEFT JOIN plugins p ON p.id = r.plugin_id
LEFT JOIN plugin_author_answers a
    ON (a.plugin_id, a.from_key, a.to_key) = (r.plugin_id, r.from_key, r.to_key)
WHERE (r.registry_id = p.source_registry_id
       OR p.id IS NULL AND lower(trim(s.public_key_ed25519)) = d.authority)
  AND NOT EXISTS (SELECT FROM plugin_author_keys f
      WHERE (f.plugin_id, f.author_key) = (r.plugin_id, r.to_key))
ORDER BY r.plugin_id, r.registry_id;

UPDATE plugin_registries SET index_etag = '';
