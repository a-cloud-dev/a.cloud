SELECT l.plugin_id, l.digest, o.capability, o.name, o.host, o.port
FROM plugin_component_scopes s
JOIN plugin_component_live_members l ON (l.scope, l.generation) = (s.scope, s.active_generation)
CROSS JOIN LATERAL plugin_outgoing(l.manifest_json) o
JOIN plugin_component_grants g
  ON (g.scope, g.plugin_id, g.capability, g.resource)
   = (l.scope, l.plugin_id, o.capability, o.resource)
WHERE s.scope = $1 AND l.plugin_id = ANY($2)
