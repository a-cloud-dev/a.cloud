INSERT INTO plugin_file_seen
    (scope, tenant, plugin_id, root_id, node_id, parent_id, name, is_dir, etag, is_walked, not_before)
SELECT $1, $2, $3, n.id, n.id, n.parent_id, n.name, n.is_dir, n.etag, false, $5
FROM nodes n WHERE n.id = $4
ON CONFLICT (scope, tenant, plugin_id, root_id, node_id) DO UPDATE SET not_before = excluded.not_before
