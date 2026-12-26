WITH RECURSIVE walk AS (
    SELECT id, 0 AS depth
    FROM nodes
    WHERE owner_id = $1 AND parent_id IS NULL
    UNION ALL
    SELECT c.id, w.depth + 1
    FROM walk w
    JOIN nodes c ON c.parent_id = w.id
                AND c.name = $2[w.depth + 1]
                AND c.trashed_at IS NULL
    WHERE w.depth < cardinality($2)
)
SELECT
    {{entry_one}},
    31 AS permissions,
    FALSE AS is_mount
FROM walk w
JOIN nodes n ON n.id = w.id
JOIN users o ON o.id = n.owner_id
WHERE w.depth = cardinality($2)
