SELECT m.plugin_id,
    m.manifest_json -> 'begins' AS begins,
    coalesce(m.manifest_json -> 'capabilities' -> 'scopes' ? 'acloud:platform/files', false)
        AND EXISTS (SELECT 1 FROM plugin_component_grants g
            WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
                AND g.capability = 'acloud:platform/files' AND g.resource = '') AS has_files
FROM plugin_component_scopes s
JOIN plugin_component_live_members m ON (m.scope, m.generation) = (s.scope, s.active_generation)
JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (m.plugin_id, m.digest)
WHERE s.scope = $1 AND m.manifest_json ? 'begins'
ORDER BY m.plugin_id
