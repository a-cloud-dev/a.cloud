SELECT DISTINCT g.tenant, g.plugin_id, g.node_id AS root_id
FROM plugin_file_grants g
JOIN plugin_component_scopes s ON s.scope = $1
JOIN plugin_component_live_members m
    ON m.scope = s.scope AND m.generation = s.active_generation AND m.plugin_id = g.plugin_id
JOIN plugin_component_subscriptions a
    ON (a.scope, a.consumer, a.consumer_digest, a.source) = ($1, m.plugin_id, m.digest, 'platform')
    AND a.name IN ('file.changed', 'file.removed', 'folder.withdrawn')
