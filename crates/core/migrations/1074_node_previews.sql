CREATE TABLE node_previews (
    node_id bigint PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    version text NOT NULL,
    small bytea NOT NULL,
    large bytea NOT NULL
);
