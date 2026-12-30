DELETE FROM dead_blobs
WHERE blob = $1 AND dead_since < $2
RETURNING (
    EXISTS (SELECT 1 FROM nodes n WHERE n.blob = $1)
    OR EXISTS (SELECT 1 FROM versions v WHERE v.blob = $1)
    OR EXISTS (SELECT 1 FROM plugin_component_artifacts a WHERE a.blob_hash = $1)
    OR EXISTS (SELECT 1 FROM plugin_component_assets x WHERE x.blob_hash = $1 OR x.br_blob_hash = $1)
    OR EXISTS (SELECT 1 FROM plugin_component_files f WHERE f.blob_hash = $1)
    OR EXISTS (SELECT 1 FROM plugin_blobs p WHERE p.blob = $1)
    OR EXISTS (SELECT 1 FROM plugin_artwork w WHERE w.blob_hash = $1)
) AS is_used
