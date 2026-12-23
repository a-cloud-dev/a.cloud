SELECT id FROM dav_collections WHERE id = ANY($1) ORDER BY id FOR UPDATE
