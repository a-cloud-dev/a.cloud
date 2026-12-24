SELECT *
FROM (
    SELECT a.*, sum(a.size) OVER (ORDER BY a.id) - a.size AS before, count(*) OVER () AS found
    FROM (
        SELECT o.id, o.collection_id, o.uri, o.uid, o.etag, o.data, o.size, o.created_at, o.modified_at
        FROM dav_objects o
        WHERE o.collection_id = $1 AND o.id > $2
        ORDER BY o.id
        LIMIT $3
    ) a
) b
WHERE b.before < $4
ORDER BY b.id
