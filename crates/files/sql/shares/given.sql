SELECT
    {{share}}
FROM {{shares}}
WHERE s.sharer_id = $1 AND sharer.id = $1 AND node_is_reachable(s.node_id)
ORDER BY s.id DESC
