UPDATE nodes
SET trashed_at = NULL, parent_id = $2, name = $3, modified_by = $4, etag = fresh_etag()
WHERE id = $1
