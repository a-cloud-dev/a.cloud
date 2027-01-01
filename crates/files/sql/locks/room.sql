SELECT owns($1, n.id, n.owner_id) AS is_file_owner,
       (SELECT count(*) FROM node_locks l WHERE l.owner_id = $1 AND l.expires_at > $3) AS held,
       EXISTS (
           SELECT 1
           FROM node_locks l
           WHERE l.expires_at > $3
             AND ($4 OR l.is_exclusive)
             AND (l.node_id = $2
                  OR (l.is_infinite AND node_has_ancestor($2, l.node_id))
                  OR ($5 AND node_has_ancestor(l.node_id, $2)))
       ) AS is_taken
FROM nodes n
WHERE n.id = $2
  AND n.trashed_at IS NULL
  AND (owns($1, n.id, n.owner_id) OR share_bits($1, n.id, $3) & 2 = 2)
