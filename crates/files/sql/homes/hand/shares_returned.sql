UPDATE shares SET sharer_id = $3, handed_by = NULL
WHERE node_id = ANY($1) AND sharer_id = $2 AND handed_by = $3
