SELECT count(*)
FROM nodes n
WHERE n.id = $2
  AND (owns($1, n.id, n.owner_id) OR share_bits($1, n.id, $3) & 1 = 1)
