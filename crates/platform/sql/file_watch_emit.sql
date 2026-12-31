WITH heard AS (
    SELECT 1 FROM plugin_component_scopes s
    JOIN plugin_component_live_members m
        ON m.scope = s.scope AND m.generation = s.active_generation AND m.plugin_id = $3
    JOIN plugin_component_subscriptions a
        ON (a.scope, a.consumer, a.consumer_digest, a.source, a.name)
         = ($1, m.plugin_id, m.digest, 'platform', $4)
    WHERE s.scope = $1
),
superseded AS (
    DELETE FROM plugin_work
    WHERE scope = $1 AND tenant = $2 AND plugin_id = $3 AND kind = 'event'
        AND name = 'file.changed' AND job_key = $5 AND $4 <> 'file.changed'
        AND claimed_until IS NULL AND failed_at IS NULL
)
INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
SELECT $1, $2, $3, 'event', $4, $5,
    jsonb_build_object('id', gen_random_uuid()::text, 'source', 'platform',
        'subject', jsonb_build_object('kind', $6::text, 'id', $7::text), 'at', $8::bigint),
    $8, $8
FROM heard
ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key,
    (CASE WHEN kind = 'job' THEN coalesce(agent_key, 0) ELSE 0 END))
    WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
    DO UPDATE SET payload = excluded.payload, run_at = least(plugin_work.run_at, excluded.run_at), attempts = 0
