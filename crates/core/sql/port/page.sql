SELECT *
FROM (
    SELECT a.*, sum(a.size) OVER (ORDER BY a.id) - a.size AS before, count(*) OVER () AS found
    FROM (
        SELECT o.id, o.collection_id, o.uri, o.uid, o.etag, o.data, o.size, o.component, o.first_start, o.last_end,
        o.is_recurring, o.class, o.created_at, o.modified_at
        FROM dav_objects o
        WHERE o.collection_id = ANY($1) AND o.id > $2
          AND ($3::bigint IS NULL OR (o.component = 'VEVENT'
               AND (o.last_end IS NULL OR o.last_end > $3)
               AND (o.first_start IS NULL OR o.first_start < $4)))
        ORDER BY o.id
        LIMIT $5
    ) a
) b
WHERE b.before < $6
ORDER BY b.id
