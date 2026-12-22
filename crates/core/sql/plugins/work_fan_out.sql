WITH taken AS (
    DELETE FROM plugin_work
    WHERE id IN (SELECT id FROM plugin_work WHERE scope = $1 AND kind = 'published'
                 ORDER BY id LIMIT 500 FOR UPDATE SKIP LOCKED)
    RETURNING id, scope, tenant, plugin_id, name, payload, run_at, created_at
)
INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
SELECT t.scope, t.tenant, m.plugin_id, 'event', t.name,
    t.payload || jsonb_build_object('id', t.id::text, 'source', t.plugin_id, 'at', t.created_at),
    t.run_at, t.created_at
FROM taken t
JOIN plugin_component_scopes s ON s.scope = t.scope
JOIN plugin_component_live_members m ON m.scope = s.scope AND m.generation = s.active_generation
WHERE coalesce(m.manifest_json -> 'subscriptions', '[]')
    @> jsonb_build_array(jsonb_build_object('source', t.plugin_id, 'name', t.name))
ORDER BY t.id
