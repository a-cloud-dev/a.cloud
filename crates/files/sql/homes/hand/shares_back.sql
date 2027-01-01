UPDATE shares s SET sharer_id = $2, handed_by = CASE WHEN waits_for($2, n.id) THEN $1 END
FROM nodes n
WHERE s.sharer_id = $1 AND n.id = s.node_id AND n.owner_id = $2
