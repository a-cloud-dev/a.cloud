SELECT a.plugin_id AS consumer, a.digest AS consumer_digest,
    wanted ->> 'source' AS source, wanted ->> 'name' AS name,
    EXISTS (SELECT 1 FROM plugin_component_subscriptions s
        WHERE (s.scope, s.consumer, s.consumer_digest, s.source, s.name)
            = ($1, a.plugin_id, a.digest, wanted ->> 'source', wanted ->> 'name')) AS approved,
    sent.text,
    sent.text IS NULL AND CASE WHEN wanted ->> 'source' = 'platform'
        THEN wanted ->> 'name' NOT IN ('person.removed', 'group.removed', 'mail.changed', 'chat.changed',
            'collection.changed', 'collection.alarm', 'file.changed', 'file.removed', 'folder.withdrawn')
        ELSE true END AS undeclared
FROM plugin_component_artifacts a
CROSS JOIN LATERAL jsonb_array_elements(coalesce(a.manifest_json -> 'subscriptions', '[]')) AS wanted
LEFT JOIN LATERAL (
    SELECT event ->> 'text' AS text
    FROM plugin_component_artifacts sender
    CROSS JOIN LATERAL jsonb_array_elements(coalesce(sender.manifest_json -> 'events', '[]')) AS event
    WHERE sender.plugin_id = wanted ->> 'source' AND event ->> 'name' = wanted ->> 'name'
      AND (sender.plugin_id, sender.digest) IN (SELECT * FROM unnest($2::text[], $3::text[]))
) AS sent ON true
WHERE (a.plugin_id, a.digest) IN (SELECT * FROM unnest($2::text[], $3::text[]))
ORDER BY 1, 3, 4
