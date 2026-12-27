UPDATE nodes SET parent_id = $2, etag = fresh_etag() WHERE parent_id = $1
