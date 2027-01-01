WITH known AS (
    SELECT plugin_id, digest, manifest_json FROM plugin_component_artifacts
    WHERE (plugin_id, digest) IN (SELECT * FROM unnest($2::text[], $3::text[]))
    UNION ALL
    SELECT $4::text, $5::text, $6::jsonb WHERE $4 IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM plugin_component_artifacts a WHERE (a.plugin_id, a.digest) = ($4, $5))
)
SELECT a.plugin_id AS consumer, a.digest AS consumer_digest,
    wanted ->> 'source' AS source, wanted ->> 'name' AS name,
    EXISTS (SELECT 1 FROM plugin_component_subscriptions s
        WHERE (s.scope, s.consumer, s.consumer_digest, s.source, s.name)
            = ($1, a.plugin_id, a.digest, wanted ->> 'source', wanted ->> 'name')) AS approved,
    sent.text, sent.sender,
    sent.text IS NULL AND CASE WHEN wanted ->> 'source' = 'platform'
        THEN wanted ->> 'name' NOT IN ('person.removed', 'group.removed', 'group.changed', 'mail.changed',
            'file.changed', 'file.removed', 'folder.withdrawn', 'reads.changed', 'reading.ended')
        ELSE true END AS undeclared
FROM known a
CROSS JOIN LATERAL jsonb_array_elements(coalesce(a.manifest_json -> 'subscriptions', '[]')) AS wanted
LEFT JOIN LATERAL (
    SELECT event -> 'text' AS text, sender.plugin_id AS sender
    FROM known sender
    CROSS JOIN LATERAL jsonb_array_elements(coalesce(sender.manifest_json -> 'events', '[]')) AS event
    WHERE event ->> 'name' = wanted ->> 'name' AND jsonb_typeof(event -> 'text') = 'object'
      AND wanted ->> 'source' IN (sender.plugin_id, event ->> 'interface')
    ORDER BY EXISTS (SELECT 1 FROM plugin_component_approvals p
        WHERE (p.scope, p.consumer, p.consumer_digest, p.provider, p.provider_digest)
            = ($1, a.plugin_id, a.digest, sender.plugin_id, sender.digest)) DESC, sender.plugin_id
    LIMIT 1
) AS sent ON true
WHERE NOT (wanted ->> 'source' = 'platform' AND wanted ->> 'name' IN ('thing.handed-over', 'thing.deleted'))
ORDER BY 1, 3, 4
