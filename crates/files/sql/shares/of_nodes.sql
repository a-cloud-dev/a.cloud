SELECT
    {{share}}
FROM {{shares}}
WHERE s.node_id = ANY($2) AND (s.sharer_id = $1 OR n.owner_id = $1)
ORDER BY s.id
