(
    n.owner_id <> $1
    AND EXISTS (SELECT 1 FROM shares s WHERE s.node_id = n.id AND {{applicable}})
)
