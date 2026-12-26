DELETE FROM shares s
USING nodes n
WHERE n.id = s.node_id
  AND s.sharer_id = ANY($1)
  AND s.sharer_id <> n.owner_id
  AND share_bits(s.sharer_id, s.node_id, $2) & 16 = 0
RETURNING s.user_id, s.group_id
