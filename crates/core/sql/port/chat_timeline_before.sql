SELECT e.event_id
FROM chat_events e
JOIN chat_visibility_spans s ON s.room_id = e.room_id AND s.user_id = $2
    AND e.stream_pos >= s.from_pos AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos)
WHERE e.room_id = $1 AND e.stream_pos < $3
    AND e.event_type IN ('m.room.message', 'm.room.encrypted', 'm.room.member', 'm.room.name',
        'm.room.topic')
    AND coalesce(e.content -> 'm.relates_to' ->> 'rel_type', '') NOT IN ('m.replace', 'm.annotation',
        'm.thread')
ORDER BY e.stream_pos DESC
LIMIT $4
