UPDATE nodes SET modified_by = NULL WHERE id = ANY(ARRAY(
    SELECT id FROM nodes WHERE modified_by = $1 LIMIT $2 FOR NO KEY UPDATE SKIP LOCKED))
