SELECT
    {{share}}
FROM {{shares}}
WHERE s.node_id = ANY($2) AND (s.sharer_id = $1 OR n.owner_id = $1) AND NOT {{waits}}
ORDER BY s.id
