INSERT INTO plugin_file_seen (scope, tenant, plugin_id, root_id, node_id, parent_id, name, is_dir, etag)
SELECT $1, $2, $3, $4, * FROM unnest($5::bigint[], $6::bigint[], $7::text[], $8::boolean[], $9::text[])
ON CONFLICT (scope, tenant, plugin_id, root_id, node_id) DO UPDATE SET
    parent_id = excluded.parent_id, name = excluded.name, is_dir = excluded.is_dir,
    etag = excluded.etag, is_gone = false, is_walked = true, not_before = 0
