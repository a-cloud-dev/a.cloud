SELECT generation, created_at
FROM plugin_component_generations
WHERE scope = $1
