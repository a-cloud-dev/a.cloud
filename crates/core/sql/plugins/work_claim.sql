UPDATE plugin_work
SET claimed_until = $3, attempts = attempts + 1
WHERE id IN (
    SELECT w.id
    FROM plugin_work w
    JOIN plugin_component_scopes s ON s.scope = w.scope
    JOIN plugin_component_live_members m
        ON m.scope = s.scope AND m.generation = s.active_generation AND m.plugin_id = w.plugin_id
    WHERE w.scope = $1 AND w.kind IN ('event', 'job') AND w.failed_at IS NULL
      AND w.run_at <= $2 AND (w.claimed_until IS NULL OR w.claimed_until < $2)
      AND w.plugin_id <> ALL($4)
    ORDER BY w.run_at, w.id
    LIMIT $5
    FOR UPDATE OF w SKIP LOCKED)
RETURNING id, tenant, plugin_id, kind, name, payload, attempts
