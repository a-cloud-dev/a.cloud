DROP TRIGGER dead_blobs_keep_mail ON dead_blobs;
DROP TABLE mail_picture_consents, mail_draft_keys, mail_outbox, mail_change_counters, mail_heads,
    mail_destinations, mail_sts_policies, mail_dkim_retired, mail_rates, mail_vacation_sent,
    mail_vacation, mail_rules, mail_settings, mail_queue_recipients, mail_queue, mail_expunged,
    mail_mailbox_messages, mail_messages, mail_thread_ids, mail_threads, mail_mailboxes,
    mail_addresses, mail_domains;
DROP FUNCTION mail_guard_live_blob(), mail_heads_of_placements(), mail_heads_of_merges(),
    mail_refresh_heads(BIGINT[], BIGINT[]), mail_bump_mailboxes(), mail_outbox_changed(),
    mail_delivery_changed(), mail_bump_user(BIGINT), plugin_work_announce_mail(),
    search_mail_membership_changed(), search_mail_message_deleted(), search_mailbox_role_changed();

DELETE FROM search_doc WHERE kind = 4;
DELETE FROM search_outbox WHERE kind IN (4, 22);
DELETE FROM plugin_work WHERE name = 'mail.changed';
DELETE FROM plugin_component_subscriptions WHERE source = 'platform' AND name = 'mail.changed';
DELETE FROM plugin_component_grants
    WHERE capability IN ('acloud:platform/mail', 'acloud:platform/mail-delivery');
DELETE FROM notification_preferences WHERE app = 'mail';
DELETE FROM exposure_policies WHERE target_kind = 'app' AND target_id = 'mail';
DELETE FROM settings WHERE key = 'mail.relay';
