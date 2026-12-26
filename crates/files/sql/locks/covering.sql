WITH RECURSIVE up AS (
    SELECT id, parent_id FROM nodes WHERE id = ANY($1)
    UNION
    SELECT n.id, n.parent_id FROM nodes n JOIN up ON n.id = up.parent_id
)
SELECT l.node_id, l.owner_id, l.token, l.is_exclusive, l.is_infinite,
       l.owner_info, l.timeout, l.expires_at
FROM node_locks l
JOIN up ON up.id = l.node_id
WHERE l.expires_at > $2
  AND (l.is_infinite OR l.node_id = ANY($1))
ORDER BY l.id
