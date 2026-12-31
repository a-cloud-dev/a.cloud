INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
SELECT s.scope, $1, $2, 'event', $3, $4,
    jsonb_build_object('id', gen_random_uuid()::text, 'source', 'platform',
        'subject', jsonb_build_object('kind', 'person', 'id', $4), 'at', $5::bigint),
    $5, $5
FROM plugin_component_scopes s
JOIN plugin_component_live_members m
    ON m.scope = s.scope AND m.generation = s.active_generation AND m.plugin_id = $2
JOIN plugin_component_subscriptions a
    ON (a.scope, a.consumer, a.consumer_digest, a.source, a.name)
     = (s.scope, m.plugin_id, m.digest, 'platform', $3)
ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key,
    (CASE WHEN kind = 'job' THEN coalesce(agent_key, 0) ELSE 0 END))
    WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
    DO UPDATE SET payload = excluded.payload, run_at = least(plugin_work.run_at, excluded.run_at), attempts = 0
