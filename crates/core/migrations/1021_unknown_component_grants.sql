DELETE FROM plugin_component_grants
WHERE capability NOT IN (
    'http', 'files:read', 'files:write', 'users:read', 'mail:send', 'events:emit',
    'entity:links', 'storage:kv', 'storage:collections', 'service-identity'
);
