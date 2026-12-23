SELECT o.id, o.collection_id, o.uri, o.uid, o.etag, o.data, o.size, o.component, o.first_start, o.last_end,
        o.is_recurring, o.class, o.created_at, o.modified_at
FROM dav_objects o
JOIN dav_collections c ON c.id = o.collection_id
WHERE c.owner_id = $1 AND c.kind = 'calendar' AND o.component = 'VEVENT'
  AND (o.last_end IS NULL OR o.last_end > $2)
  AND o.data ILIKE '%NEEDS-ACTION%'
ORDER BY o.first_start, o.id
LIMIT $3
