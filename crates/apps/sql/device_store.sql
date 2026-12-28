SELECT p.installed_at,
       COALESCE(COALESCE(m.manifest_json, p.manifest_json) -> 'capabilities' -> 'scopes' ? $3, false)
       AND EXISTS (
           SELECT 1 FROM plugin_component_grants g
           WHERE (g.scope, g.plugin_id, g.capability, g.resource) = ($1, p.id, $3, '')
       ) AS is_permitted
FROM plugins p
LEFT JOIN plugin_component_scopes s ON s.scope = $1
LEFT JOIN plugin_component_live_members m
    ON (m.scope, m.generation, m.plugin_id) = (s.scope, s.active_generation, p.id)
WHERE p.id = $2
LIMIT 1
