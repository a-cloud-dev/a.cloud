SELECT e.plugin_id AS id, coalesce(o.name, e.plugin_id) AS name,
    'app' AS kind, e.manager_id AS manager, e.ended_at AS at
FROM plugin_management_ended e LEFT JOIN plugin_data_owners o ON o.plugin_id = e.plugin_id
WHERE e.allowed_at IS NULL
UNION ALL SELECT e.source_id, coalesce(r.name, e.source_id), 'source', e.manager_id, e.ended_at
FROM plugin_source_management_ended e LEFT JOIN plugin_registries r ON r.id = e.source_id
WHERE e.allowed_at IS NULL
UNION ALL SELECT pool, pool, 'pool', manager_id, ended_at
FROM app_pool_management_ended WHERE allowed_at IS NULL
ORDER BY at DESC, kind, id, manager
