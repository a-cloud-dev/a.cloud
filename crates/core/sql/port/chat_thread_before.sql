SELECT e.event_id
FROM (
    SELECT $5::text AS event_id
    UNION ALL
    SELECT r.event_id FROM chat_events r
    WHERE r.room_id = $1 AND r.content -> 'm.relates_to' ->> 'event_id' = $5
        AND r.content -> 'm.relates_to' ->> 'rel_type' = 'm.thread'
) w
JOIN chat_events e ON e.event_id = w.event_id AND e.room_id = $1
JOIN chat_visibility_spans s ON s.room_id = e.room_id AND s.user_id = $2
    AND e.stream_pos >= s.from_pos AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos)
WHERE e.stream_pos < $3
ORDER BY e.stream_pos DESC
LIMIT $4
