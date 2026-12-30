SELECT DISTINCT k.tenant, k.plugin_id, k.person_id, k.look_at FROM plugin_kind_grants k
JOIN users u ON u.id = k.person_id AND NOT u.is_disabled
JOIN plugin_component_scopes s ON s.scope = $1
JOIN plugin_component_live_members m
    ON m.scope = s.scope AND m.generation = s.active_generation AND m.plugin_id = k.plugin_id
JOIN plugin_component_subscriptions a
    ON (a.scope, a.consumer, a.consumer_digest, a.source, a.name)
     = ($1, m.plugin_id, m.digest, 'platform', 'reads.changed')
WHERE k.given_at IS NOT NULL AND k.kinds <> '{}' AND k.look_at <= $2 AND k.retry_at <= $3
ORDER BY k.look_at, k.person_id LIMIT 20
