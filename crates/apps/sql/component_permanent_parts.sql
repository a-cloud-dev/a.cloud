SELECT m.plugin_id AS plugin, m.digest, m.plugin_epoch AS epoch, a.name, a.port, a.encryption
FROM plugin_component_scopes s
JOIN plugin_component_live_members l ON (l.scope, l.generation) = (s.scope, s.active_generation)
JOIN plugin_component_members m
  ON (m.scope, m.generation, m.plugin_id) = (l.scope, l.generation, l.plugin_id)
LEFT JOIN LATERAL (
  SELECT p ->> 'name' AS name, (p ->> 'port')::integer AS port, p ->> 'encryption' AS encryption
  FROM jsonb_array_elements(l.manifest_json -> 'ports') p
  JOIN plugin_component_grants g
    ON (g.scope, g.plugin_id, g.capability, g.resource) = (m.scope, m.plugin_id,
        CASE p ->> 'encryption' WHEN 'always' THEN 'inbound' ELSE 'inbound-plain' END, p ->> 'port')
) a ON true
WHERE s.scope = $1
  AND (a.port IS NOT NULL OR jsonb_array_length(COALESCE(l.manifest_json -> 'workers', '[]')) > 0)
ORDER BY 1, 5
