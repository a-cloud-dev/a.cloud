DELETE FROM shares s
USING nodes n
WHERE n.id = s.node_id
  AND s.sharer_id IN (
      SELECT unnest($1::bigint[])
      UNION
      SELECT user_id FROM group_members WHERE group_id = ANY($2)
  )
  AND {{sharer}} = s.sharer_id
  AND NOT owns(s.sharer_id, n.id, n.owner_id)
  AND share_bits_at(s.sharer_id, s.node_id, $3, 0) & 16 = 0
RETURNING s.user_id, s.group_id
