SELECT
    {{share}}
FROM {{shares}}
WHERE {{applicable}}
  AND NOT owns($1, n.id, n.owner_id) AND sharer.id <> $1 AND node_is_reachable(s.node_id)
ORDER BY s.group_id IS NOT NULL, s.id
