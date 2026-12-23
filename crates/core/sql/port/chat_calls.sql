SELECT c.room_id, c.state_key, e.sender, e.content ->> 'device_id' AS device
FROM chat_current_state c
JOIN chat_events e ON e.event_id = c.event_id
JOIN chat_memberships mine
    ON mine.room_id = c.room_id AND mine.user_id = $2 AND mine.membership = 'join'
JOIN chat_current_state theirs
    ON theirs.room_id = c.room_id AND theirs.event_type = 'm.room.member'
    AND theirs.state_key = e.sender
JOIN chat_events membership
    ON membership.event_id = theirs.event_id AND membership.content ->> 'membership' = 'join'
WHERE c.room_id = ANY($1) AND c.event_type = 'org.matrix.msc3401.call.member'
    AND e.content ->> 'device_id' IS NOT NULL
    AND e.origin_server_ts + CASE
        WHEN jsonb_typeof(e.content -> 'expires') = 'number'
        THEN (e.content ->> 'expires')::numeric
        ELSE 14400000
    END > $3
ORDER BY c.room_id, e.sender, device
