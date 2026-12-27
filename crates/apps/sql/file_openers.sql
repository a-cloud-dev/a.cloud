SELECT m.plugin_id,
    m.manifest_json -> 'opens' AS opens,
    coalesce(m.manifest_json -> 'creates', '[]'::jsonb) AS creates,
    p.assets_digest
FROM plugin_component_scopes s
JOIN plugin_component_live_members m ON (m.scope, m.generation) = (s.scope, s.active_generation)
JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (m.plugin_id, m.digest)
WHERE s.scope = $1
    AND m.manifest_json ? 'opens'
    AND coalesce(m.manifest_json -> 'capabilities' -> 'scopes' ? 'acloud:platform/files', false)
    AND EXISTS (SELECT 1 FROM plugin_component_grants g
        WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
            AND g.capability = 'acloud:platform/files' AND g.resource = '')
ORDER BY m.plugin_id
