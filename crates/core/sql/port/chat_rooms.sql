SELECT found.room_id, found.kind, found.membership, found.latest_pos
FROM (
    SELECT m.room_id, r.kind, m.membership,
        CASE WHEN m.membership = 'join' THEN r.last_stream_pos ELSE m.stream_pos END AS latest_pos
    FROM chat_memberships m JOIN chat_rooms r ON r.room_id = m.room_id
    WHERE m.user_id = $1 AND m.membership IN ('join', 'invite')
        AND ($2::text[] IS NULL OR m.room_id = ANY($2))
) found
WHERE (found.latest_pos, found.room_id) < ($3, $4)
ORDER BY found.latest_pos DESC, found.room_id DESC
LIMIT $5
