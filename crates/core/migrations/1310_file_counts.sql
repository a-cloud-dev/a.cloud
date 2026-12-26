CREATE TABLE file_counts (
    owner_id BIGINT PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    nodes BIGINT NOT NULL DEFAULT 0,
    version_bytes BIGINT NOT NULL DEFAULT 0
);
INSERT INTO file_counts (owner_id, nodes, version_bytes)
    SELECT id, node_count, version_bytes FROM users;

CREATE OR REPLACE FUNCTION nodes_counted_in() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO file_counts (owner_id, nodes)
        SELECT owner_id, count(*) FROM added GROUP BY owner_id
    ON CONFLICT (owner_id) DO UPDATE SET nodes = file_counts.nodes + excluded.nodes;
    RETURN NULL;
END
$$;

CREATE OR REPLACE FUNCTION nodes_counted_out() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    UPDATE file_counts f SET nodes = f.nodes - c.n
    FROM (SELECT owner_id, count(*) AS n FROM removed GROUP BY owner_id) c WHERE f.owner_id = c.owner_id;
    RETURN NULL;
END
$$;

CREATE OR REPLACE FUNCTION versions_counted_in() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO file_counts (owner_id, version_bytes)
        SELECT owner_id, sum(size) FROM added GROUP BY owner_id
    ON CONFLICT (owner_id) DO UPDATE SET version_bytes = file_counts.version_bytes + excluded.version_bytes;
    RETURN NULL;
END
$$;

CREATE OR REPLACE FUNCTION versions_counted_out() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    UPDATE file_counts f SET version_bytes = f.version_bytes - c.total
    FROM (SELECT owner_id, sum(size) AS total FROM removed GROUP BY owner_id) c WHERE f.owner_id = c.owner_id;
    RETURN NULL;
END
$$;

ALTER TABLE users DROP COLUMN node_count, DROP COLUMN version_bytes;
