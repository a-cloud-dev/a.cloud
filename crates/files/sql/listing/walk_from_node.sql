WITH RECURSIVE walk AS (
    SELECT $3::bigint AS id, 0 AS depth
    UNION ALL
    SELECT c.id, w.depth + 1
    FROM walk w
    JOIN nodes c ON c.parent_id = w.id
                AND c.name = $4[w.depth + 1]
                AND c.trashed_at IS NULL
    WHERE w.depth < cardinality($4)
)
SELECT
    {{entry_one}},
    share_bits($1, n.id, $2) AS permissions,
    FALSE AS is_mount
FROM walk w
JOIN nodes n ON n.id = w.id
JOIN users o ON o.id = {{shown_owner}}
WHERE w.depth = cardinality($4)
