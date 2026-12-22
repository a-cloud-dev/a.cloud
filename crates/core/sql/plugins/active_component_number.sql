SELECT active_generation
FROM plugin_component_scopes
WHERE scope = $1 AND active_generation > 0
