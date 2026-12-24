SELECT id, collection_id, uri, uid, etag, data, size, created_at, modified_at
FROM dav_objects
WHERE collection_id = $1
  AND ($2::text IS NULL OR search_text ILIKE '%' || $2 || '%')
ORDER BY uri
LIMIT $3
