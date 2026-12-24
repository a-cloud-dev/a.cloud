WITH found AS (
    SELECT o.id, o.collection_id, o.uid, o.etag, o.title, lower(o.title) COLLATE "C" AS sort
    FROM dav_objects o
    WHERE o.collection_id = ANY($1)
      AND ($2::text IS NULL OR o.search_text ILIKE $2)
      AND ($3::text IS NULL OR o.categories @> ARRAY[$3])
)
SELECT (SELECT count(*) FROM found) AS total, f.id, f.collection_id, f.uid, f.etag, f.title, f.sort
FROM found f
WHERE $4::text IS NULL OR (f.sort, f.id) > ($4 COLLATE "C", $5)
ORDER BY f.sort, f.id
LIMIT $6
