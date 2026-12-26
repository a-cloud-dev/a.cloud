SELECT p.id AS app, COALESCE(p.manifest_json -> 'names' ->> 'en', p.manifest_json ->> 'name', p.id) AS name
FROM plugin_component_grants g
JOIN plugins p ON p.id = g.plugin_id
WHERE g.capability IN ('inbound', 'inbound-plain') AND g.resource = $1 AND g.plugin_id <> $2
LIMIT 1
