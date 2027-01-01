SELECT
    {{share}}
FROM {{shares}}
WHERE s.sharer_id = $1 AND NOT {{waits}} AND node_is_reachable(s.node_id)
ORDER BY s.id DESC
