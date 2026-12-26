WITH RECURSIVE missing AS (
    SELECT s.node_id, s.is_dir FROM plugin_file_seen s
    WHERE (s.scope, s.tenant, s.plugin_id, s.root_id) = ($1, $2, $3, $4)
        AND s.parent_id = ANY ($5)
        AND s.node_id <> s.root_id
        AND NOT EXISTS (SELECT 1 FROM nodes n
            WHERE n.id = s.node_id AND n.parent_id = s.parent_id AND n.trashed_at IS NULL)
        AND s.node_id <> ALL ($6)
    UNION ALL
    SELECT s.node_id, s.is_dir FROM missing m
    JOIN plugin_file_seen s
        ON (s.scope, s.tenant, s.plugin_id, s.root_id, s.parent_id) = ($1, $2, $3, $4, m.node_id)
    WHERE s.node_id <> ALL ($6)
)
DELETE FROM plugin_file_seen s USING missing m
WHERE (s.scope, s.tenant, s.plugin_id, s.root_id, s.node_id) = ($1, $2, $3, $4, m.node_id)
RETURNING s.node_id, s.is_dir
