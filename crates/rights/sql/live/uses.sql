SELECT m.scope, m.generation, m.plugin_id, g.capability, g.resource
FROM plugin_component_live_members m
JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
WHERE (g.resource = '' AND m.manifest_json -> 'capabilities' -> 'scopes' ? g.capability)
   OR (g.capability = 'http' AND m.manifest_json -> 'capabilities' -> 'http' ? g.resource)
