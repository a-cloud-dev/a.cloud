SELECT artifact.manifest_json
FROM plugin_component_current active
JOIN plugin_component_artifacts artifact
  ON (artifact.plugin_id, artifact.digest) = (active.consumer, active.consumer_digest)
WHERE (active.consumer, active.consumer_digest, active.provider, active.provider_digest,
       active.interface_id, active.activation_epoch) = ($1, $2, $3, $4, $5, $6)
  AND artifact.manifest_json IS NOT NULL
