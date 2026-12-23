INSERT INTO dav_objects
    (collection_id, uri, uid, etag, data, size, component, first_start, last_end, is_recurring,
     search_text, created_at, modified_at, class, title, categories)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $12, $13, $14, $15)
ON CONFLICT (collection_id, uri) DO UPDATE SET
    uid = excluded.uid, etag = excluded.etag, data = excluded.data, size = excluded.size,
    component = excluded.component, first_start = excluded.first_start,
    last_end = excluded.last_end, is_recurring = excluded.is_recurring,
    search_text = excluded.search_text, modified_at = excluded.modified_at, class = excluded.class,
    title = excluded.title, categories = excluded.categories
RETURNING id, collection_id, uri, uid, etag, data, size, component, first_start, last_end,
          is_recurring, class, created_at, modified_at
