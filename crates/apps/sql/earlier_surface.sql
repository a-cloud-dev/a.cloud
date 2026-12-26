SELECT p.manifest_json #>> ARRAY['surfaces', $4::text, 'script'] AS script
FROM plugin_component_reachable_editions e
JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (e.plugin_id, e.digest)
JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (e.scope, e.plugin_id)
WHERE e.scope = $1 AND e.plugin_id = $2 AND p.assets_digest = $3 AND e.replaced_at > $5
  AND g.capability = 'acloud:surface' AND g.resource = ''
  AND COALESCE(e.manifest_json -> 'capabilities' -> 'scopes' ? 'acloud:surface', false)
  AND p.manifest_json #>> ARRAY['surfaces', $4::text, 'script'] IS NOT NULL
LIMIT 1
