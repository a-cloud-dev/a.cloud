DELETE FROM shares WHERE id = ANY(ARRAY(
    SELECT id FROM shares WHERE sharer_id = $1 LIMIT $2))
