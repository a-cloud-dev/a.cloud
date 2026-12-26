CREATE TABLE upload_reservations (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL,
    upload TEXT NOT NULL,
    bytes BIGINT NOT NULL CHECK (bytes >= 0),
    renewed_at BIGINT NOT NULL
);
CREATE INDEX upload_reservations_user ON upload_reservations (user_id);
CREATE INDEX upload_reservations_renewed ON upload_reservations (renewed_at);
