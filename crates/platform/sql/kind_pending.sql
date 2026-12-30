SELECT s.node_id, n.etag FROM plugin_kind_seen s
JOIN nodes n ON n.id = s.node_id AND n.trashed_at IS NULL
WHERE (s.tenant, s.plugin_id, s.person_id) = ($1, $2, $3) AND s.is_dir AND s.etag = ''
ORDER BY s.node_id LIMIT $4
