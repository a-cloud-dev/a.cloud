shares s
JOIN nodes n ON n.id = s.node_id
JOIN users sharer ON sharer.id = s.sharer_id
LEFT JOIN users p ON p.id = s.user_id
LEFT JOIN groups g ON g.id = s.group_id
