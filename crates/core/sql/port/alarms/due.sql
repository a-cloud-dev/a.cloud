SELECT d.object_id, d.revision, o.collection_id, o.uid, o.data, o.title, o.class, o.last_end, o.is_recurring
FROM collection_alarm_due d
JOIN dav_objects o ON o.id = d.object_id
JOIN dav_collections c ON c.id = o.collection_id
WHERE d.due_at <= $1 AND c.kind = 'calendar'
ORDER BY d.due_at, d.object_id
LIMIT $2
