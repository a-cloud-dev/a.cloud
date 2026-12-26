SELECT
    {{entry_many}},
    b.bits AS permissions,
    TRUE AS is_mount,
    CASE WHEN su.is_team THEN 'team' ELSE su.username END AS sharer_username,
    ARRAY(
        SELECT c.name
        FROM nodes c
        WHERE c.parent_id = parent.id
          AND c.trashed_at IS NULL
          AND (c.name = n.name OR (c.name >= n.name || ' (' AND c.name < n.name || ' )'))
    ) AS clashes
FROM parent
JOIN (
    SELECT node_id, min(share_id) AS first_share FROM my GROUP BY node_id
) m ON TRUE
JOIN nodes n ON n.id = m.node_id AND n.owner_id <> $1
JOIN shares fs ON fs.id = m.first_share
JOIN users su ON su.id = fs.sharer_id
JOIN users o ON o.id = n.owner_id
CROSS JOIN LATERAL (SELECT share_bits($1, n.id, $2) AS bits) b
WHERE parent.parent_id IS NULL AND parent.owner_id = $1 AND b.bits > 0
