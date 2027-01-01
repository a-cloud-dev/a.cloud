UPDATE nodes SET owner_id = $3 WHERE id = ANY($1) AND owner_id = $2
