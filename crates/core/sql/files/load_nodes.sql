SELECT
    {{node_columns}},
    CASE WHEN n.owner_id = $1 THEN 31 ELSE share_bits($1, n.id, $2) END AS bits,
    node_is_reachable(n.id) AS is_reachable
FROM nodes n
WHERE n.id = ANY($3)
