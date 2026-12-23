SELECT o.id, o.collection_id, o.uri, o.uid, o.etag, o.data, o.size, o.component, o.first_start, o.last_end,
        o.is_recurring, o.class, o.created_at, o.modified_at
FROM unnest($1::bigint[], $2::text[]) WITH ORDINALITY AS k (collection_id, uid, position)
JOIN dav_objects o ON o.collection_id = k.collection_id AND o.uid = k.uid
ORDER BY k.position
