SELECT
    {{share}}
FROM {{shares}}
WHERE s.node_id = ANY($2) AND (sharer.id = $1 OR owns($1, n.id, n.owner_id))
ORDER BY s.id
