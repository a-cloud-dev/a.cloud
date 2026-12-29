INSERT INTO plugin_kind_seen AS seen
    (tenant, plugin_id, person_id, node_id, is_dir, etag, seq)
SELECT $1, $2, $3, r.id, r.is_dir, CASE WHEN r.is_dir THEN '' ELSE r.etag END,
    CASE WHEN NOT r.is_dir THEN nextval('plugin_kind_seq') END
FROM unnest($4::bigint[], $5::boolean[], $6::text[]) AS r (id, is_dir, etag)
ON CONFLICT (tenant, plugin_id, person_id, node_id) DO NOTHING
