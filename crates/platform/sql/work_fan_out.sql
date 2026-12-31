WITH taken AS (
    DELETE FROM plugin_work
    WHERE id IN (SELECT id FROM plugin_work WHERE scope = $1 AND kind = 'published'
                 ORDER BY id LIMIT 500 FOR UPDATE SKIP LOCKED)
    RETURNING id, scope, tenant, plugin_id, name, job_key, payload, run_at, created_at, agent_key
)
INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at,
    agent_key)
SELECT t.scope, t.tenant, m.plugin_id, 'event', t.name, t.job_key,
    t.payload || jsonb_build_object('id', t.id::text, 'source', a.source, 'sender', t.plugin_id,
        'at', t.created_at),
    t.run_at, t.created_at, t.agent_key
FROM taken t
JOIN plugin_component_scopes s ON s.scope = t.scope
JOIN plugin_component_live_members m ON m.scope = s.scope AND m.generation = s.active_generation
JOIN LATERAL (
    SELECT heard.source FROM plugin_component_subscriptions heard
    WHERE (heard.scope, heard.consumer, heard.consumer_digest, heard.name)
        = (t.scope, m.plugin_id, m.digest, t.name)
      AND (heard.source = t.plugin_id OR heard.source IN (
          SELECT event ->> 'interface'
          FROM plugin_component_live_connections c
          JOIN plugin_component_live_members sender
              ON (sender.scope, sender.generation, sender.plugin_id)
               = (c.scope, c.generation, c.provider)
          CROSS JOIN LATERAL jsonb_array_elements(sender.manifest_json -> 'events') AS event
          WHERE (c.scope, c.generation, c.consumer, c.provider)
              = (m.scope, m.generation, m.plugin_id, t.plugin_id)
            AND event ->> 'name' = t.name
            AND event ->> 'interface' = split_part(c.interface_id, '@', 1)))
    ORDER BY heard.source = t.plugin_id DESC, heard.source LIMIT 1
) AS a ON true
ORDER BY t.id
ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key,
    (CASE WHEN kind = 'job' THEN coalesce(agent_key, 0) ELSE 0 END))
    WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
    DO UPDATE SET payload = excluded.payload, run_at = least(plugin_work.run_at, excluded.run_at), attempts = 0,
        agent_key = excluded.agent_key
