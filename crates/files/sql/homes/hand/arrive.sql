UPDATE nodes SET owner_id = $2, parent_id = $3, name = $4, etag = fresh_etag()
WHERE id = $1
RETURNING size
