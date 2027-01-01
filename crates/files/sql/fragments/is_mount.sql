(
    EXISTS (SELECT 1 FROM shares s WHERE s.node_id = n.id AND {{applicable}})
    AND NOT owns($1, n.id, n.owner_id)
)
