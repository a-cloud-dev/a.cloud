SELECT w.room_id, o.user_id
FROM unnest($1::text[]) AS w(room_id)
CROSS JOIN LATERAL (
    SELECT m.user_id FROM chat_memberships m
    WHERE m.room_id = w.room_id AND m.membership IN ('join', 'invite') AND m.user_id <> $2
    ORDER BY m.stream_pos
    LIMIT 4
) o
