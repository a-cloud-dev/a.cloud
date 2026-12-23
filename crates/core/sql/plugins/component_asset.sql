SELECT a.media_type, a.blob_hash, a.size, a.br_blob_hash, a.br_size
FROM plugin_component_live_members m
JOIN plugin_component_scopes s ON (s.scope, s.active_generation) = (m.scope, m.generation)
JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (m.plugin_id, m.digest)
JOIN plugin_component_assets a ON (a.plugin_id, a.digest) = (m.plugin_id, m.digest)
WHERE m.scope = $1 AND m.plugin_id = $2 AND p.assets_digest = $3 AND a.variant = $4 AND a.path = $5
LIMIT 1
