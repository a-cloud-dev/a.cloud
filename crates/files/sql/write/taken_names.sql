SELECT name
FROM nodes
WHERE parent_id = $1 AND trashed_at IS NULL AND name = ANY($2)
