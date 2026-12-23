WITH taken AS (
    DELETE FROM plugin_work
    WHERE id IN (SELECT id FROM plugin_work WHERE scope = $1 AND kind = 'published'
                 ORDER BY id LIMIT 500 FOR UPDATE SKIP LOCKED)
    RETURNING id, scope, tenant, plugin_id, name, job_key, payload, run_at, created_at
)
INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
SELECT t.scope, t.tenant, m.plugin_id, 'event', t.name, t.job_key,
    t.payload || jsonb_build_object('id', t.id::text, 'source', t.plugin_id, 'at', t.created_at),
    t.run_at, t.created_at
FROM taken t
JOIN plugin_component_scopes s ON s.scope = t.scope
JOIN plugin_component_live_members m ON m.scope = s.scope AND m.generation = s.active_generation
JOIN plugin_component_subscriptions a
    ON (a.scope, a.consumer, a.consumer_digest, a.source, a.name)
     = (t.scope, m.plugin_id, m.digest, t.plugin_id, t.name)
ORDER BY t.id
ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key)
    WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
    DO UPDATE SET payload = excluded.payload, run_at = excluded.run_at, attempts = 0
