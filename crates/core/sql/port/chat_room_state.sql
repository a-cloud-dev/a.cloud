SELECT c.room_id, c.event_type, e.content::text AS content, e.sender
FROM chat_current_state c JOIN chat_events e ON e.event_id = c.event_id
WHERE c.room_id = ANY($1) AND c.state_key = ''
    AND c.event_type IN ('m.room.name', 'm.room.topic', 'm.room.avatar', 'm.room.encryption',
        'm.room.power_levels', 'm.room.create')
