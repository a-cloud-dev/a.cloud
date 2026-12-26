WITH
{{my_shares}},
parent AS NOT MATERIALIZED (
    SELECT p.id, p.owner_id, p.parent_id,
           CASE WHEN p.owner_id = $1 THEN 31 ELSE share_bits($1, p.id, $2) END AS bits
    FROM nodes p
    WHERE p.id = $3
),
direct AS (
    SELECT m.node_id, share_bits($1, m.node_id, $2) AS bits
    FROM (SELECT DISTINCT node_id FROM my) m
),
page AS (
    SELECT c.id
    FROM nodes c
    WHERE c.parent_id = $3 AND c.trashed_at IS NULL AND c.name COLLATE "C" > $4
    ORDER BY c.name COLLATE "C"
    LIMIT $5
)
SELECT
    {{entry_many}},
    parent.bits | COALESCE(d.bits, 0) AS permissions,
    FALSE AS is_mount
FROM page
CROSS JOIN parent
JOIN nodes n ON n.id = page.id
JOIN users o ON o.id = n.owner_id
LEFT JOIN direct d ON d.node_id = n.id
WHERE parent.bits > 0
ORDER BY n.name COLLATE "C"
