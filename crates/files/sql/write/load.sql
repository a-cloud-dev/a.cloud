SELECT
    {{node}},
    {{held}} AS held,
    node_is_reachable(n.id) AS is_reachable,
    {{is_mount}} AS is_mount
FROM nodes n
WHERE n.id = ANY($3)
