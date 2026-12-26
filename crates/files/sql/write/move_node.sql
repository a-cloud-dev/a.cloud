UPDATE nodes
SET parent_id = $2, name = $3, mime = $4, modified_by = $5, etag = fresh_etag()
WHERE id = $1
