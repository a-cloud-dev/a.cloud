SELECT found.event_id
FROM unnest($1::text[]) AS w(room_id)
CROSS JOIN LATERAL (
    SELECT e.event_id FROM chat_events e
    WHERE e.room_id = w.room_id
        AND e.event_type IN ('m.room.message', 'm.room.encrypted')
        AND e.redacted_by IS NULL
        AND coalesce(e.content -> 'm.relates_to' ->> 'rel_type', '') <> 'm.replace'
        AND EXISTS (SELECT 1 FROM chat_visibility_spans s
            WHERE s.room_id = e.room_id AND s.user_id = $2 AND e.stream_pos >= s.from_pos
                AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos))
    ORDER BY e.stream_pos DESC
    LIMIT 1
) found
