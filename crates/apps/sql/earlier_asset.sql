SELECT a.media_type, a.blob_hash, a.size, a.br_blob_hash, a.br_size
FROM plugin_component_reachable_editions e
JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (e.plugin_id, e.digest)
JOIN plugin_component_assets a ON (a.plugin_id, a.digest) = (e.plugin_id, e.digest)
WHERE e.scope = $1 AND e.plugin_id = $2 AND p.assets_digest = $3 AND a.variant = $4 AND a.path = $5
  AND e.replaced_at > $6
LIMIT 1
