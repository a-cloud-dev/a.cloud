SELECT l.id, l.token,
       l.owner_id = $1 AS is_holder,
       (u.is_admin OR owns($1, n.id, n.owner_id) OR share_bits($1, l.node_id, $2) & 16 = 16) AS is_privileged
FROM node_locks l
JOIN nodes n ON n.id = l.node_id
JOIN users u ON u.id = $1
WHERE l.expires_at > $2
  AND (l.node_id = $3 OR (l.is_infinite AND node_has_ancestor($3, l.node_id)))
