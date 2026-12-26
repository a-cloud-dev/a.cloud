SELECT
    {{entry_one}},
    CASE WHEN n.owner_id = $1 THEN 31 ELSE share_bits($1, n.id, $2) END AS permissions,
    {{is_mount}} AS is_mount
FROM nodes n
JOIN users o ON o.id = n.owner_id
WHERE n.id = ANY($3)
