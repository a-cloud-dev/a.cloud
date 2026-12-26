SELECT count(*)
FROM nodes n
WHERE n.id = $2
  AND (n.owner_id = $1 OR share_bits($1, n.id, $3) & 1 = 1)
