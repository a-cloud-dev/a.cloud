SELECT name, count(*) AS count
FROM dav_objects o, unnest(o.categories) AS name
WHERE o.collection_id = ANY($1)
GROUP BY name
ORDER BY lower(name), name
LIMIT 500
