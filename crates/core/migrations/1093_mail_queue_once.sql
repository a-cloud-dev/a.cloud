ALTER TABLE mail_queue ADD COLUMN outbox_id BIGINT;
CREATE UNIQUE INDEX mail_queue_outbox ON mail_queue (outbox_id) WHERE outbox_id IS NOT NULL;
