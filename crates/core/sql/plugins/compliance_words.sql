SELECT DISTINCT w.value
FROM plugin_component_scopes sc
JOIN plugin_component_live_members m ON (m.scope, m.generation) = (sc.scope, sc.active_generation)
CROSS JOIN LATERAL jsonb_array_elements_text(coalesce(m.manifest_json -> 'dav' -> 'compliance', '[]'::jsonb)) AS w
WHERE sc.scope = $1
    AND EXISTS (SELECT 1 FROM plugin_component_grants g
        WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id) AND g.capability = 'serve')
ORDER BY w.value
