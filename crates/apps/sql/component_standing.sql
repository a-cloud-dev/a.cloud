SELECT revision, nullif(active_generation, 0) AS active
FROM plugin_component_scopes
WHERE scope = $1
