WITH fresh AS (
    INSERT INTO collection_alarms_sent (user_id, collection_id, uid, starts_at, minutes)
    VALUES ($1, $2, $3, $4, $5)
    ON CONFLICT DO NOTHING
    RETURNING user_id
)
INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
SELECT s.scope, s.scope, 'platform', 'published', 'collection.alarm',
    jsonb_build_object(
        'subject', jsonb_build_object('kind', 'calendar', 'id', $2::text),
        'alarm', jsonb_build_object(
            'person', f.user_id::text, 'uid', $3::text, 'title', $6::text,
            'start', $4::bigint, 'fires', $7::bigint)),
    m.micros, m.micros
FROM fresh f, plugin_component_scopes s,
    (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
WHERE s.active_generation > 0 AND EXISTS (
    SELECT 1 FROM plugin_component_subscriptions a
    WHERE a.scope = s.scope AND a.source = 'platform' AND a.name = 'collection.alarm')
