CREATE TABLE design_checkpoints (
    node_id BIGINT PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    drive_etag TEXT NOT NULL,
    seq BIGINT NOT NULL CHECK (seq > 0),
    authority_state BYTEA NOT NULL CHECK (octet_length(authority_state) BETWEEN 1 AND 8388608),
    latest_batch BYTEA NOT NULL CHECK (octet_length(latest_batch) BETWEEN 1 AND 2097152)
);
