SELECT EXISTS (SELECT 1
        FROM jsonb_array_elements(coalesce(m.manifest_json -> 'resources', '[]')) AS declared
        WHERE declared ->> 'kind' = $2)
FROM plugin_component_live_members m
JOIN plugin_component_scopes c ON c.scope = m.scope AND c.active_generation = m.generation
WHERE m.plugin_id = $1
LIMIT 1
