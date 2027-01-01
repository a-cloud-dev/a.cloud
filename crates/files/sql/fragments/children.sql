direct AS MATERIALIZED (
    SELECT m.node_id, share_bits($1, m.node_id, $2) AS bits
    FROM (SELECT DISTINCT node_id FROM my) m
)
SELECT
    {{entry_many}},
    parent.bits | COALESCE(d.bits, 0) AS permissions,
    FALSE AS is_mount,
    NULL::text AS sharer_username,
    NULL::text[] AS clashes
FROM page
CROSS JOIN parent
JOIN nodes n ON n.id = page.id
JOIN users o ON o.id = COALESCE(parent.home, n.owner_id)
LEFT JOIN direct d ON d.node_id = n.id
WHERE parent.bits > 0
