DELETE FROM shares WHERE id = ANY(ARRAY(
    SELECT id FROM shares WHERE user_id = $1 LIMIT $2))
