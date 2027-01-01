DELETE FROM versions WHERE id = ANY(ARRAY(
    SELECT id FROM versions WHERE owner_id = $1 ORDER BY id LIMIT $2))
