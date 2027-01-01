UPDATE shares SET sharer_id = $3, handed_by = $2 WHERE node_id = ANY($1) AND sharer_id = $2
