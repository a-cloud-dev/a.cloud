WITH RECURSIVE
{{live_link}},
walk AS (
    SELECT node_id AS id, permissions, 0 AS depth FROM link
    UNION ALL
    SELECT c.id, w.permissions, w.depth + 1
    FROM walk w
    JOIN nodes c ON c.parent_id = w.id
                AND c.name = $3[w.depth + 1]
                AND c.trashed_at IS NULL
    WHERE w.depth < cardinality($3)
)
SELECT
    {{link_entry}},
    w.permissions
FROM walk w
JOIN nodes n ON n.id = w.id
JOIN users o ON o.id = n.owner_id
WHERE w.depth = cardinality($3)
