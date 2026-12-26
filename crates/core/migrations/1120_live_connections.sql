CREATE VIEW plugin_component_live_connections AS
SELECT e.scope, e.generation, e.consumer, e.interface_id,
       pm.plugin_id AS provider, pm.digest AS provider_digest,
       pm.blob_hash AS provider_blob_hash, e.provider_export
FROM plugin_component_edges e
JOIN plugin_component_live_members cm
  ON (cm.scope, cm.generation, cm.plugin_id) = (e.scope, e.generation, e.consumer)
JOIN plugin_component_live_members pm
  ON (pm.scope, pm.generation, pm.plugin_id) = (e.scope, e.generation, e.provider)
JOIN plugin_component_approvals a
  ON (a.scope, a.consumer, a.consumer_digest, a.interface_id, a.provider, a.provider_digest)
   = (e.scope, e.consumer, cm.digest, e.interface_id, e.provider, pm.digest)
  AND a.serial = e.approval_serial
WHERE NOT EXISTS (
    SELECT 1 FROM plugin_component_revoked_edges r
    WHERE (r.scope, r.generation, r.consumer, r.interface_id)
        = (e.scope, e.generation, e.consumer, e.interface_id));
