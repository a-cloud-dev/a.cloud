CREATE TABLE plugin_servers (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    need text NOT NULL,
    host text NOT NULL,
    port integer NOT NULL CHECK (port BETWEEN 1 AND 65535),
    in_network boolean NOT NULL,
    ca text,
    created_at bigint NOT NULL,
    PRIMARY KEY (tenant, plugin_id, host, port)
);
