INSERT INTO plugin_kind_seen (tenant, plugin_id, person_id, node_id, is_dir, etag, is_dirty)
SELECT $1, $2, $3, r.id, r.is_dir, CASE WHEN r.is_dir THEN '' ELSE r.etag END, NOT r.is_dir
FROM unnest($4::bigint[], $5::boolean[], $6::text[]) AS r (id, is_dir, etag)
ON CONFLICT (tenant, plugin_id, person_id, node_id) DO NOTHING
