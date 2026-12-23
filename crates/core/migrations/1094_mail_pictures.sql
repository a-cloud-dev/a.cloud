CREATE TABLE mail_picture_consents (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    scope TEXT NOT NULL CHECK (scope IN ('message', 'sender')),
    subject TEXT NOT NULL CHECK (length(subject) <= 320),
    created_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, scope, subject)
);
