CREATE TABLE outgoing_messages (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    plugin_id TEXT NOT NULL,
    key TEXT NOT NULL CHECK (length(key) BETWEEN 1 AND 128),
    subject TEXT NOT NULL,
    recipients TEXT[] NOT NULL,
    statuses TEXT[] NOT NULL,
    details TEXT[] NOT NULL,
    content BYTEA,
    send_at BIGINT NOT NULL,
    state TEXT NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting', 'sending', 'sent', 'failed')),
    error TEXT NOT NULL DEFAULT '',
    attempts INTEGER NOT NULL DEFAULT 0,
    claimed_until BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    UNIQUE (user_id, plugin_id, key)
);
CREATE INDEX outgoing_messages_due ON outgoing_messages (send_at) WHERE state IN ('waiting', 'sending');
CREATE INDEX outgoing_messages_sent_by ON outgoing_messages (user_id, created_at);
