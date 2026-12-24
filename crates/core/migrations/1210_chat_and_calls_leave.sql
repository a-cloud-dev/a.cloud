DROP TRIGGER chat_user_disabled ON users;
DROP TRIGGER chat_media_keeps_blob ON dead_blobs;
DELETE FROM chat_media;

DROP TABLE chat_streams, chat_server, chat_signing_key, chat_rooms, chat_events, chat_current_state,
    chat_memberships, chat_visibility_spans, chat_receipts, chat_account_data, chat_notifications,
    chat_devices, chat_device_keys, chat_one_time_keys, chat_fallback_keys, chat_to_device,
    chat_cross_signing_keys, chat_key_signatures, chat_key_backup_versions, chat_key_backup_keys,
    chat_device_list_changes, chat_pushers, chat_push_rules, chat_push_queue, chat_media,
    chat_login_tokens, chat_blocks, chat_openid_tokens, chat_port_keys, call_rooms, call_admissions;

DROP FUNCTION chat_server_write_once(), chat_note_device_list_change(), chat_user_disabled(),
    chat_media_keeps_blob(), chat_media_claims_blob(), chat_media_releases_blob(),
    chat_port_event_added(), chat_port_membership_changed(), plugin_work_announce_chat(bigint[]),
    search_chat_event_changed(), search_chat_encryption_seen(), search_room_key(text);

DELETE FROM iam_rules
WHERE scope_kind = 'room'
   OR EXISTS (SELECT 1 FROM unnest(actions) AS named (id) WHERE named.id LIKE 'chat.%');
DELETE FROM search_doc WHERE kind = 5;
DELETE FROM search_outbox WHERE kind IN (5, 23);
DELETE FROM plugin_work WHERE name = 'chat.changed';
DELETE FROM plugin_component_subscriptions WHERE source = 'platform' AND name = 'chat.changed';
DELETE FROM plugin_component_grants
WHERE capability IN ('acloud:platform/chat', 'acloud:platform/calls');
DELETE FROM notification_preferences WHERE app IN ('chat', 'calls');
DELETE FROM exposure_policies WHERE target_kind = 'app' AND target_id = 'chat';
