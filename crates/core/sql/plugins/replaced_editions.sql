SELECT o.plugin_id, oa.version AS old_version, na.version AS new_version
FROM plugin_component_members o
JOIN plugin_component_artifacts oa ON (oa.plugin_id, oa.digest) = (o.plugin_id, o.digest)
LEFT JOIN plugin_component_members n
    ON (n.scope, n.generation, n.plugin_id) = (o.scope, $3, o.plugin_id)
LEFT JOIN plugin_component_artifacts na ON (na.plugin_id, na.digest) = (n.plugin_id, n.digest)
WHERE o.scope = $1 AND o.generation = $2 AND n.digest IS DISTINCT FROM o.digest
