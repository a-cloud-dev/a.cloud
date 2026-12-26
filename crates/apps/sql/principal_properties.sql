SELECT m.plugin_id,
    p.value ->> 'namespace' AS namespace,
    p.value ->> 'name' AS name,
    p.value -> 'href' AS hrefs
FROM plugin_component_scopes sc
JOIN plugin_component_live_members m ON (m.scope, m.generation) = (sc.scope, sc.active_generation)
CROSS JOIN LATERAL jsonb_array_elements(coalesce(m.manifest_json -> 'dav' -> 'principal', '[]'::jsonb)) AS p
JOIN plugin_claims c
    ON c.plugin_id = m.plugin_id AND c.kind = 'property'
    AND c.value = (p.value ->> 'namespace') || ' ' || (p.value ->> 'name')
WHERE sc.scope = $1
    AND EXISTS (SELECT 1 FROM plugin_component_grants g
        WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id) AND g.capability = 'serve')
    AND NOT EXISTS (SELECT 1 FROM jsonb_array_elements_text(p.value -> 'href') AS h(target)
        WHERE h.target NOT IN ('mailto:{email}', 'principal:principals/users/{account}')
            AND NOT EXISTS (SELECT 1 FROM plugin_component_grants g
                WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id) AND g.capability = 'serve'
                    AND starts_with(h.target, g.resource || '/')))
ORDER BY m.plugin_id
