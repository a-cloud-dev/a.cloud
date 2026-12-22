SELECT EXISTS (
    SELECT 1
    FROM plugin_component_live_members m
    JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND g.capability = $5 AND g.resource = ''
      AND COALESCE(m.manifest_json -> 'capabilities' -> 'scopes' ? $5, false))
