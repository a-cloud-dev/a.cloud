WITH RECURSIVE up AS (
    SELECT id AS of_node, id, parent_id, is_dir FROM nodes
    WHERE id = ANY($1) AND node_is_reachable(id)
    UNION ALL
    SELECT up.of_node, n.id, n.parent_id, n.is_dir FROM nodes n JOIN up ON n.id = up.parent_id
)
SELECT up.of_node, g.node_id, g.person_id, g.can_write, g.given_at
FROM plugin_file_grants g
JOIN up ON up.id = g.node_id
JOIN users u ON u.id = g.person_id AND NOT u.is_disabled
WHERE g.tenant = $2 AND g.plugin_id = $3 AND (up.is_dir OR NOT $4)
ORDER BY g.can_write DESC, g.given_at
