SELECT CASE
    WHEN bool_or(NOT (p.enabled AND p.status = 'active')) THEN 'off'
    WHEN count(*) > 0 OR EXISTS (
        SELECT 1 FROM plugin_component_refusals r
        WHERE (r.scope, r.plugin_id, r.kind, r.subject)
            = ($1, $3, 'connection', split_part($4, '@', 1))) THEN 'refused'
    ELSE 'missing' END
FROM plugin_component_edges e
JOIN plugins p ON p.id = e.provider
WHERE e.scope = $1 AND e.generation = $2 AND e.consumer = $3 AND e.interface_id = $4
