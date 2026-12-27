SELECT DISTINCT ON (a.blob_hash, a.media_type) a.blob_hash, a.media_type, a.br_blob_hash, a.br_size
FROM unnest($1::text[], $2::text[]) AS asked (blob_hash, media_type)
JOIN plugin_component_assets a USING (blob_hash, media_type)
ORDER BY a.blob_hash, a.media_type, a.br_blob_hash
