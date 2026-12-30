WITH due AS (
    SELECT DISTINCT r.tenant, r.plugin_id, l.person
    FROM plugin_resources_left l
    JOIN plugin_resources r USING (number)
    JOIN plugins p ON p.id = r.plugin_id
    WHERE l.held_at IS NOT NULL AND r.owner_id IS NULL
      AND (l.told_again_at IS NULL OR l.told_again_at <= $2 - $3)
      AND NOT EXISTS (SELECT 1 FROM plugin_resources_kept k
                      WHERE k.number = r.number AND k.decided IS DISTINCT FROM 'given')
      AND (SELECT count(*) FROM plugin_resources_kept k JOIN plugin_resources o USING (number)
           WHERE (o.tenant, o.plugin_id) = (r.tenant, r.plugin_id)) < $1
      AND NOT EXISTS (
          SELECT 1 FROM plugin_work w
          WHERE w.name = 'person.removed' AND w.failed_at IS NULL
            AND w.payload -> 'subject' ->> 'id' = l.person::text
            AND ((w.kind = 'published' AND w.plugin_id = 'platform')
                 OR (w.kind = 'event' AND w.plugin_id = r.plugin_id
                     AND w.payload ->> 'source' = 'platform')))
),
given_up AS (
    DELETE FROM plugin_work w USING due d
    WHERE (w.scope, w.tenant, w.plugin_id, w.kind, w.name)
          = (d.tenant, d.tenant, d.plugin_id, 'event', 'person.removed')
      AND w.payload ->> 'source' = 'platform'
      AND w.payload -> 'subject' ->> 'id' = d.person::text AND w.failed_at IS NOT NULL
)
INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
SELECT d.tenant, d.tenant, d.plugin_id, 'event', 'person.removed',
    jsonb_build_object('id', gen_random_uuid()::text, 'source', 'platform',
        'sender', 'platform', 'at', m.micros,
        'subject', jsonb_build_object('kind', 'person', 'id', d.person::text)),
    m.micros, m.micros
FROM due d, (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
RETURNING tenant, plugin_id, (payload -> 'subject' ->> 'id')::bigint AS person
