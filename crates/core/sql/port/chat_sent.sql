SELECT event_id FROM chat_events
WHERE txn_user_id = $1 AND txn_device_id = $2 AND room_id = $3 AND txn_id = $4
