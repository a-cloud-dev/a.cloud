SELECT s.scope
FROM plugin_component_scopes s
JOIN plugin_component_members m ON (m.scope, m.generation) = (s.scope, s.active_generation)
WHERE m.plugin_id = $1
ORDER BY s.scope
