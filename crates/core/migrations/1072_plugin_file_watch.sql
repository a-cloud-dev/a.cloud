CREATE TABLE plugin_file_seen (
    scope text NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    root_id bigint NOT NULL,
    node_id bigint NOT NULL,
    parent_id bigint,
    name text NOT NULL,
    is_dir boolean NOT NULL,
    etag text NOT NULL,
    is_gone boolean NOT NULL DEFAULT false,
    checked_at bigint NOT NULL DEFAULT 0,
    is_walked boolean NOT NULL DEFAULT true,
    not_before bigint NOT NULL DEFAULT 0,
    PRIMARY KEY (scope, tenant, plugin_id, root_id, node_id)
);
CREATE INDEX plugin_file_seen_parent ON plugin_file_seen (scope, tenant, plugin_id, root_id, parent_id);
CREATE INDEX plugin_file_seen_roots ON plugin_file_seen (scope) WHERE node_id = root_id;
