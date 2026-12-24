SELECT uri, etag, size, modified_at
FROM dav_objects
WHERE collection_id = $1
ORDER BY uri
