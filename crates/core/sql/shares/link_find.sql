WITH RECURSIVE
{{live_link}},
up AS (
    SELECT id, parent_id, name, 0 AS height FROM nodes WHERE id = $3
    UNION ALL
    SELECT p.id, p.parent_id, p.name, up.height + 1
    FROM up
    JOIN s ON s.node_id <> up.id
    JOIN nodes p ON p.id = up.parent_id
)
SELECT
    {{entry_plain}},
    s.permissions,
    FALSE AS is_mount,
    ARRAY(SELECT id FROM up ORDER BY height DESC) AS trail_ids,
    ARRAY(SELECT name FROM up ORDER BY height DESC) AS trail_names
FROM s
JOIN nodes n ON n.id = $3 AND n.trashed_at IS NULL
JOIN users o ON o.id = n.owner_id
WHERE EXISTS (SELECT 1 FROM up WHERE up.id = s.node_id)
  AND node_is_reachable($3)
