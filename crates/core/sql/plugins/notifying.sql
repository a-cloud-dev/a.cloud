SELECT DISTINCT m.plugin_id
FROM plugin_component_scopes sc
JOIN plugin_component_live_members m ON (m.scope, m.generation) = (sc.scope, sc.active_generation)
JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
WHERE g.capability = 'acloud:platform/notifications' AND g.resource = ''
  AND COALESCE(m.manifest_json -> 'capabilities' -> 'scopes' ? g.capability, false)
  AND COALESCE(m.manifest_json -> 'notifications', '{}'::jsonb) <> '{}'::jsonb
ORDER BY m.plugin_id
