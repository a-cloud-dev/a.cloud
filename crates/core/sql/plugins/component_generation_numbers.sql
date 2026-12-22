SELECT generation
FROM plugin_component_generations
WHERE scope = $1
ORDER BY generation DESC
