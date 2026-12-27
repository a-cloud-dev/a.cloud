SELECT plugin_id, capability, resource
FROM plugin_component_grants
WHERE scope = $1
ORDER BY plugin_id, capability, resource
