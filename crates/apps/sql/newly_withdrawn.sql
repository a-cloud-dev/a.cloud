SELECT a.plugin_id
FROM unnest($2::text[], $3::text[]) AS wanted(plugin_id, digest)
JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (wanted.plugin_id, wanted.digest)
JOIN plugins p ON p.id = a.plugin_id
JOIN plugin_withdrawals w
    ON w.registry_id = p.source_registry_id AND w.plugin_id = p.id AND w.version IN ('', a.version)
WHERE NOT EXISTS (
    SELECT FROM plugin_component_scopes s
    JOIN plugin_component_members m ON (m.scope, m.generation) = (s.scope, s.active_generation)
    WHERE s.scope = $1 AND (m.plugin_id, m.digest) = (a.plugin_id, a.digest))
ORDER BY a.plugin_id
LIMIT 1
