SELECT e.consumer, cm.digest AS consumer_digest, e.interface_id, e.provider,
       pm.digest AS provider_digest, e.provider_export, e.required
FROM plugin_component_edges e
JOIN plugin_component_members cm
  ON (cm.scope, cm.generation, cm.plugin_id) = (e.scope, e.generation, e.consumer)
JOIN plugin_component_members pm
  ON (pm.scope, pm.generation, pm.plugin_id) = (e.scope, e.generation, e.provider)
WHERE e.scope = $1 AND e.generation = $2
ORDER BY cm.position, e.interface_id
