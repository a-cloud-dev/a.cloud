SELECT e.event_id
FROM chat_events e
JOIN chat_memberships m ON m.room_id = e.room_id AND m.user_id = $1 AND m.membership = 'join'
JOIN chat_visibility_spans s ON s.room_id = e.room_id AND s.user_id = $1
    AND e.stream_pos >= s.from_pos AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos)
WHERE e.event_type = 'm.room.message' AND (e.content ->> 'body') || '' ILIKE $2
    AND e.redacted_by IS NULL
    AND coalesce(e.content -> 'm.relates_to' ->> 'rel_type', '') <> 'm.replace'
    AND ($3::text IS NULL OR e.room_id = $3)
    AND e.stream_pos < $4
    AND e.stream_pos >= least($4, (SELECT max(stream_pos) FROM chat_events)) - 20000
ORDER BY e.stream_pos DESC
LIMIT $5
