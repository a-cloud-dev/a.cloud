UPDATE nodes SET size = 0, etag = fresh_etag() WHERE id = $1
