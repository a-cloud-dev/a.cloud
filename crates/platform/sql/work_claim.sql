WITH due AS (
    SELECT w.id, w.run_at,
        row_number() OVER (PARTITION BY w.plugin_id ORDER BY w.run_at, w.id)
            + coalesce(busy.running, 0) AS place
    FROM plugin_work w
    JOIN plugin_component_scopes s ON s.scope = w.scope
    JOIN plugin_component_live_members m
        ON m.scope = s.scope AND m.generation = s.active_generation AND m.plugin_id = w.plugin_id
    LEFT JOIN unnest($5::text[], $6::bigint[]) AS busy (plugin_id, running)
        ON busy.plugin_id = w.plugin_id
    WHERE w.scope = $1 AND w.kind IN ('event', 'job', 'source', 'webhook') AND w.failed_at IS NULL
      AND w.run_at <= $2 AND (w.plugin_id <> ALL ($9::text[]) OR w.run_at <= $10)
      AND (w.claimed_until IS NULL OR w.claimed_until < $2)
      AND (w.kind <> 'webhook' OR EXISTS (
          SELECT 1 FROM plugin_component_grants g
          WHERE (g.scope, g.plugin_id, g.capability, g.resource)
              = (w.scope, w.plugin_id, 'acloud:platform/webhooks', '')))
      AND (w.kind <> 'event' OR EXISTS (
          SELECT 1 FROM plugin_component_subscriptions a
          WHERE (a.scope, a.consumer, a.consumer_digest, a.source, a.name)
              = (w.scope, w.plugin_id, m.digest, w.payload ->> 'source',
                 CASE WHEN w.payload ->> 'source' = 'platform'
                           AND w.name IN ('thing.handed-over', 'thing.deleted')
                      THEN 'person.removed' ELSE w.name END)
            AND (strpos(a.source, ':') = 0 OR EXISTS (
                SELECT 1 FROM plugin_component_live_connections c
                WHERE (c.scope, c.generation, c.consumer, c.provider)
                    = (m.scope, m.generation, m.plugin_id, w.payload ->> 'sender')
                  AND split_part(c.interface_id, '@', 1) = a.source))))
),
chosen AS (
    SELECT id FROM plugin_work
    WHERE id IN (SELECT id FROM due WHERE place <= $7 ORDER BY run_at, id LIMIT $4)
      AND (claimed_until IS NULL OR claimed_until < $2)
    FOR UPDATE SKIP LOCKED
)
UPDATE plugin_work
SET claimed_until = $3, claimed_by = $8, attempts = attempts + 1
WHERE id IN (SELECT id FROM chosen)
RETURNING id, tenant, plugin_id, kind, name, payload, attempts, agent_key
