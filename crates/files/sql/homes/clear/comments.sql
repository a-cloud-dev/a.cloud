UPDATE file_comments SET author_id = NULL WHERE id = ANY(ARRAY(
    SELECT id FROM file_comments WHERE author_id = $1 LIMIT $2 FOR NO KEY UPDATE SKIP LOCKED))
