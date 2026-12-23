WITH RECURSIVE walk AS (
    SELECT n.id, n.parent_id, n.name, n.is_dir, n.etag FROM nodes n
    WHERE n.id = $4 AND n.trashed_at IS NULL
    UNION ALL
    SELECT c.id, c.parent_id, c.name, c.is_dir, c.etag FROM walk w
    JOIN nodes c ON c.parent_id = w.id AND c.trashed_at IS NULL
    LEFT JOIN plugin_file_seen s
        ON (s.scope, s.tenant, s.plugin_id, s.root_id, s.node_id) = ($1, $2, $3, $4, w.id)
    WHERE w.is_dir AND (s.etag IS DISTINCT FROM w.etag OR NOT s.is_walked)
)
SELECT w.id, w.parent_id, w.name, w.is_dir, w.etag
FROM walk w
LEFT JOIN plugin_file_seen s
    ON (s.scope, s.tenant, s.plugin_id, s.root_id, s.node_id) = ($1, $2, $3, $4, w.id)
WHERE (s.etag, s.name, s.parent_id) IS DISTINCT FROM (w.etag, w.name, w.parent_id)
    OR (w.id = $4 AND s.is_walked IS NOT TRUE)
