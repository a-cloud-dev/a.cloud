DELETE FROM nodes WHERE id = ANY(ARRAY(
    SELECT id FROM nodes WHERE owner_id = $1 AND NOT is_dir AND trashed_at IS NOT NULL LIMIT $2))
