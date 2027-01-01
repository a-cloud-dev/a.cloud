SELECT
    {{node}},
    {{held}} AS held,
    CASE WHEN EXISTS (SELECT FROM accounts_leaving WHERE coalesce(receiver, earlier) IS NOT NULL)
        THEN home_of(n.id) ELSE n.owner_id END AS home,
    node_is_reachable(n.id) AS is_reachable,
    {{is_mount}} AS is_mount
FROM nodes n
WHERE n.id = ANY($3)
