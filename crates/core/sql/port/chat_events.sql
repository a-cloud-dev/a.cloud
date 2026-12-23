SELECT e.event_id, e.room_id, e.stream_pos, e.event_type, e.state_key, e.sender,
    e.origin_server_ts, e.content::text AS content, e.redacted_by IS NOT NULL AS is_redacted,
    CASE WHEN e.txn_user_id = $2 THEN e.txn_id END AS txn_id
FROM unnest($1::text[]) WITH ORDINALITY AS w(event_id, place)
JOIN chat_events e ON e.event_id = w.event_id
WHERE EXISTS (SELECT 1 FROM chat_visibility_spans s
    WHERE s.room_id = e.room_id AND s.user_id = $2 AND e.stream_pos >= s.from_pos
        AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos))
ORDER BY w.place
