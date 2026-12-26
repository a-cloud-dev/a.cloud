SELECT d FROM plugin_component_artifacts a,
    jsonb_array_elements(coalesce(a.manifest_json -> 'resources', '[]')) AS d
WHERE a.plugin_id = $2 AND d ->> 'kind' = $3
    AND a.digest = coalesce($4, (SELECT m.digest FROM plugin_component_live_members m
        JOIN plugin_component_scopes c
            ON c.scope = m.scope AND c.active_generation = m.generation
        WHERE m.plugin_id = $2
        ORDER BY m.scope = $1 DESC, m.scope LIMIT 1))
LIMIT 1
