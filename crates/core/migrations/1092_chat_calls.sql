CREATE TABLE chat_call_tickets (
    token_hash BYTEA PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    room_id TEXT NOT NULL REFERENCES chat_rooms ON DELETE CASCADE,
    expires_at BIGINT NOT NULL
);
CREATE INDEX chat_call_tickets_expiry ON chat_call_tickets (expires_at);
CREATE INDEX chat_call_tickets_user ON chat_call_tickets (user_id);
