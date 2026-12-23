SELECT r.room_id
FROM chat_memberships own
JOIN chat_rooms r ON r.room_id = own.room_id AND r.kind = 'dm'
JOIN chat_memberships other ON other.room_id = r.room_id AND other.user_id = $2
    AND other.membership IN ('join', 'invite')
WHERE own.user_id = $1 AND own.membership = 'join'
    AND NOT EXISTS (SELECT 1 FROM chat_current_state c
        WHERE c.room_id = r.room_id AND c.event_type = 'm.room.encryption' AND c.state_key = '')
ORDER BY r.last_stream_pos DESC
LIMIT 1
