INSERT INTO plugin_component_revoked_edges (scope, generation, consumer, interface_id)
SELECT old.scope, old.generation, old.consumer, old.interface_id
FROM plugin_component_edges old
JOIN plugin_component_members oc
  ON (oc.scope, oc.generation, oc.plugin_id) = (old.scope, old.generation, old.consumer)
JOIN plugin_component_members op
  ON (op.scope, op.generation, op.plugin_id) = (old.scope, old.generation, old.provider)
WHERE old.scope = $1 AND old.generation < $2
  AND NOT EXISTS (
      SELECT 1
      FROM plugin_component_edges kept
      JOIN plugin_component_members kc
        ON (kc.scope, kc.generation, kc.plugin_id) = (kept.scope, kept.generation, kept.consumer)
      JOIN plugin_component_members kp
        ON (kp.scope, kp.generation, kp.plugin_id) = (kept.scope, kept.generation, kept.provider)
      WHERE kept.scope = old.scope AND kept.generation = $2
        AND kept.interface_id = old.interface_id
        AND (kc.plugin_id, kc.digest, kp.plugin_id, kp.digest)
          = (oc.plugin_id, oc.digest, op.plugin_id, op.digest))
ON CONFLICT DO NOTHING
