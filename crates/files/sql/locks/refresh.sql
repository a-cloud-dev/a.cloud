UPDATE node_locks l
SET timeout = asked.timeout, expires_at = $2 + asked.timeout
FROM (
    SELECT LEAST(GREATEST($4::bigint, 1), CASE WHEN owns($5, n.id, n.owner_id) THEN $6 ELSE $7 END) AS timeout
    FROM nodes n
    WHERE n.id = $3
) asked
WHERE l.id = (
    SELECT k.id
    FROM node_locks k
    WHERE k.token = ANY($1)
      AND k.expires_at > $2
      AND (k.node_id = $3 OR (k.is_infinite AND node_has_ancestor($3, k.node_id)))
    ORDER BY array_position($1, k.token)
    LIMIT 1
)
RETURNING l.node_id, l.owner_id, l.token, l.is_exclusive, l.is_infinite, l.owner_info, l.timeout, l.expires_at
