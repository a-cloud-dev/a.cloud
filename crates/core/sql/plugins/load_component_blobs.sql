SELECT a.plugin_id, a.digest, a.blob_hash
FROM unnest($1::text[], $2::text[]) AS wanted(plugin_id, digest)
JOIN plugin_component_artifacts a USING (plugin_id, digest)
