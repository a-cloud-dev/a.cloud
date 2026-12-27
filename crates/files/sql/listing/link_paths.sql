WITH RECURSIVE
{{live_link}},
up AS (
    SELECT n.id AS node_id, n.id, n.parent_id, n.name, n.is_dir, 0 AS depth
    FROM nodes n
    WHERE n.id = ANY($3) AND node_is_reachable(n.id)
    UNION ALL
    SELECT up.node_id, p.id, p.parent_id, p.name, p.is_dir, up.depth + 1
    FROM up
    JOIN nodes p ON p.id = up.parent_id
)
SELECT
    up.node_id,
    up.id,
    up.name,
    up.is_dir,
    FALSE AS is_trashed,
    up.id = link.node_id AS is_top,
    FALSE AS is_team,
    NULL::bigint AS home
FROM up
CROSS JOIN link
ORDER BY up.node_id, up.depth
