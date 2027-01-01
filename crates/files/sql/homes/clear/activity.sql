UPDATE file_activity SET actor_id = NULL WHERE id = ANY(ARRAY(
    SELECT id FROM file_activity WHERE actor_id = $1 LIMIT $2 FOR NO KEY UPDATE SKIP LOCKED))
