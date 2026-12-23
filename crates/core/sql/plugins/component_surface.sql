SELECT p.manifest_json #>> ARRAY['surfaces', $4::text, 'script'] AS script
FROM plugin_component_live_members m
JOIN plugin_component_scopes s ON (s.scope, s.active_generation) = (m.scope, m.generation)
JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (m.plugin_id, m.digest)
JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
WHERE m.scope = $1 AND m.plugin_id = $2 AND p.assets_digest = $3
  AND g.capability = 'acloud:surface' AND g.resource = ''
  AND COALESCE(m.manifest_json -> 'capabilities' -> 'scopes' ? 'acloud:surface', false)
  AND p.manifest_json #>> ARRAY['surfaces', $4::text, 'script'] IS NOT NULL
LIMIT 1
