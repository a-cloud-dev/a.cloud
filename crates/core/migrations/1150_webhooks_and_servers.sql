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

CREATE TABLE plugin_webhooks (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    about text NOT NULL,
    key_hash text NOT NULL UNIQUE,
    sealed text NOT NULL,
    created_at bigint NOT NULL,
    PRIMARY KEY (tenant, plugin_id, name, about)
);

CREATE TABLE plugin_webhook_repeats (
    key_hash text NOT NULL REFERENCES plugin_webhooks (key_hash) ON DELETE CASCADE,
    body_hash text NOT NULL,
    at bigint NOT NULL,
    PRIMARY KEY (key_hash, body_hash)
);

ALTER TABLE plugin_work DROP CONSTRAINT plugin_work_kind_check;
ALTER TABLE plugin_work ADD CONSTRAINT plugin_work_kind_check
    CHECK (kind IN ('published', 'event', 'job', 'search', 'source', 'webhook'));
