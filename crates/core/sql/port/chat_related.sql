SELECT e.event_id, e.event_type, e.sender, e.content::text AS content,
    e.content -> 'm.relates_to' ->> 'event_id' AS target
FROM chat_events e
WHERE e.room_id = ANY($1) AND e.content -> 'm.relates_to' ->> 'event_id' = ANY($2)
    AND e.content -> 'm.relates_to' ->> 'event_id' IS NOT NULL
    AND e.redacted_by IS NULL
    AND EXISTS (SELECT 1 FROM chat_visibility_spans s
        WHERE s.room_id = e.room_id AND s.user_id = $3 AND e.stream_pos >= s.from_pos
            AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos))
ORDER BY e.stream_pos
