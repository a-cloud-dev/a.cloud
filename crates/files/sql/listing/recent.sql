SELECT
    {{entry_one}},
    31 AS permissions,
    FALSE AS is_mount
FROM (
    SELECT *
    FROM nodes n
    WHERE owner_id = $1 AND NOT {{hidden}} AND NOT is_dir AND trashed_at IS NULL
    ORDER BY mtime DESC
    LIMIT 2000
) n
JOIN users o ON o.id = n.owner_id
WHERE node_is_reachable(n.id)
ORDER BY n.mtime DESC, n.id
LIMIT $2
