UPDATE plugin_kind_seen s SET
    etag = CASE WHEN r.is_dir THEN '' ELSE r.etag END,
    is_gone = false,
    seq = CASE WHEN r.is_dir THEN NULL ELSE nextval('plugin_kind_seq') END
FROM unnest($4::bigint[], $5::boolean[], $6::text[]) AS r (id, is_dir, etag)
WHERE (s.tenant, s.plugin_id, s.person_id, s.node_id) = ($1, $2, $3, r.id)
    AND s.etag <> '' AND (s.etag <> r.etag OR s.is_gone)
