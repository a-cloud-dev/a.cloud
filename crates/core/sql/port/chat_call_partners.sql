SELECT other.user_id
FROM chat_rooms r
JOIN chat_memberships own ON own.room_id = r.room_id AND own.user_id = $1
    AND own.membership = 'join'
JOIN chat_memberships other ON other.room_id = r.room_id AND other.user_id <> $1
    AND other.membership IN ('join', 'invite')
WHERE r.room_id = $2 AND r.kind = 'dm'
