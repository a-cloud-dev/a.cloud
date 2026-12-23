CREATE TABLE plugin_file_grants (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    node_id bigint NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    person_id bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    can_write boolean NOT NULL,
    given_at bigint NOT NULL,
    PRIMARY KEY (tenant, plugin_id, person_id, node_id)
);
CREATE INDEX plugin_file_grants_node ON plugin_file_grants (node_id);

ALTER TABLE plugin_blobs ADD COLUMN is_borrowed boolean NOT NULL DEFAULT false;
