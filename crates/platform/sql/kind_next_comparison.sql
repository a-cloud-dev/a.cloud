SELECT k.tenant, k.plugin_id, k.person_id FROM plugin_kind_grants k
JOIN users u ON u.id = k.person_id AND NOT u.is_disabled
JOIN plugin_component_scopes s ON s.scope = $1
JOIN plugin_component_live_members m
    ON m.scope = s.scope AND m.generation = s.active_generation AND m.plugin_id = k.plugin_id
LEFT JOIN plugin_kind_wanted everyone ON everyone.person_id = 0
LEFT JOIN plugin_kind_wanted own ON own.person_id = k.person_id
WHERE k.given_at IS NOT NULL AND k.kinds <> '{}' AND k.retry_at <= $2
    AND (k.sweep_after IS NOT NULL OR k.compare_at <= $2
        OR least(
            CASE WHEN everyone.generation > k.compared_everyone THEN everyone.due_at END,
            CASE WHEN own.generation > k.compared_own THEN own.due_at END) <= $2)
ORDER BY k.sweep_after IS NULL, k.compare_at, k.person_id, k.plugin_id LIMIT 20
