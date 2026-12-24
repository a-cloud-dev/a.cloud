SELECT m.plugin_id, c.value AS claim, s.value ->> 'redirect' AS redirect
FROM plugin_component_scopes sc
JOIN plugin_component_live_members m ON (m.scope, m.generation) = (sc.scope, sc.active_generation)
CROSS JOIN LATERAL jsonb_array_elements(coalesce(m.manifest_json -> 'serves', '[]'::jsonb)) AS s
JOIN plugin_claims c
    ON c.plugin_id = m.plugin_id AND c.kind = 'path' AND c.value = s.value ->> 'path'
WHERE sc.scope = $1
    AND ($2 = c.value OR starts_with($2, c.value || '/'))
    AND EXISTS (SELECT 1 FROM plugin_component_grants g
        WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
            AND g.capability = 'serve' AND g.resource = c.value)
ORDER BY length(c.value) DESC
LIMIT 1
