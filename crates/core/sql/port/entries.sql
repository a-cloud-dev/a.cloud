WITH found AS (
    SELECT o.id, o.collection_id, o.uid, o.etag, o.title, lower(o.title) COLLATE "C" AS sort
    FROM dav_objects o
    WHERE o.collection_id = ANY($1)
      AND (o.collection_id = ANY($2) OR o.class = 'PUBLIC')
      AND ($3::text IS NULL OR o.search_text ILIKE $3)
      AND ($4::text IS NULL OR o.categories @> ARRAY[$4])
)
SELECT (SELECT count(*) FROM found) AS total, f.id, f.collection_id, f.uid, f.etag, f.title, f.sort
FROM found f
WHERE $5::text IS NULL OR (f.sort, f.id) > ($5 COLLATE "C", $6)
ORDER BY f.sort, f.id
LIMIT $7
