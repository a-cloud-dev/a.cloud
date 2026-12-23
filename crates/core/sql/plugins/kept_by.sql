SELECT EXISTS (SELECT 1
        FROM jsonb_array_elements(coalesce(m.manifest_json -> 'resources', '[]')) AS declared
        WHERE declared ->> 'kind' = $2) AS is_declared,
    coalesce(m.manifest_json -> 'capabilities' -> 'scopes' ? 'acloud:platform/collections', false)
        AND EXISTS (SELECT 1 FROM plugin_component_grants g
            WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
              AND g.capability = 'acloud:platform/collections' AND g.resource = ''
        ) AS has_collections
FROM plugin_component_live_members m
JOIN plugin_component_scopes c ON c.scope = m.scope AND c.active_generation = m.generation
WHERE m.plugin_id = $1
LIMIT 1
