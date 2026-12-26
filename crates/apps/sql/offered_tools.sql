SELECT m.plugin_id, m.digest, m.manifest_json
FROM plugin_component_live_members m
JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
WHERE m.scope = $1 AND m.generation = $2
  AND g.capability = $3 AND g.resource = ''
  AND COALESCE(m.manifest_json -> 'capabilities' -> 'scopes' ? $3, false)
  AND COALESCE(jsonb_array_length(m.manifest_json -> 'tools'), 0) > 0
ORDER BY m.plugin_id
