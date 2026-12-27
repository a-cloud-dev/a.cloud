SELECT consumer, consumer_digest, interface_id, provider, provider_digest
FROM plugin_component_approvals
WHERE scope = $1
ORDER BY consumer, interface_id, provider, provider_digest
