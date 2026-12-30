SELECT
    {{share}}
FROM {{shares}}
WHERE {{applicable}}
  AND n.owner_id <> $1 AND s.sharer_id <> $1 AND node_is_reachable(s.node_id)
ORDER BY s.group_id IS NOT NULL, s.id
