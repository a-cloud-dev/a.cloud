INSERT INTO dav_objects
    (collection_id, uri, uid, etag, data, size, search_text, created_at, modified_at, title, categories)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8, $9, $10)
ON CONFLICT (collection_id, uri) DO UPDATE SET
    uid = excluded.uid, etag = excluded.etag, data = excluded.data, size = excluded.size,
    search_text = excluded.search_text, modified_at = excluded.modified_at,
    title = excluded.title, categories = excluded.categories
RETURNING id, collection_id, uri, uid, etag, data, size, created_at, modified_at
