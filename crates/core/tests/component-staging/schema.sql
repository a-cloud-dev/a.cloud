CREATE TABLE plugins (
    id text PRIMARY KEY,
    runtime text NOT NULL CHECK (runtime = 'component'),
    enabled boolean NOT NULL DEFAULT false,
    revision bigint NOT NULL DEFAULT 0
);

CREATE TABLE component_artifacts (
    plugin_id text NOT NULL REFERENCES plugins(id),
    digest text NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    version text NOT NULL,
    authority text NOT NULL,
    interface text NOT NULL,
    direction text NOT NULL CHECK (direction IN ('import', 'export')),
    PRIMARY KEY (plugin_id, digest),
    UNIQUE (plugin_id, version)
);

CREATE TABLE component_approvals (
    consumer text NOT NULL,
    consumer_digest text NOT NULL,
    provider text NOT NULL,
    provider_digest text NOT NULL,
    PRIMARY KEY (consumer, consumer_digest, provider, provider_digest),
    FOREIGN KEY (consumer, consumer_digest) REFERENCES component_artifacts(plugin_id, digest),
    FOREIGN KEY (provider, provider_digest) REFERENCES component_artifacts(plugin_id, digest),
    CHECK (consumer <> provider)
);

CREATE TABLE component_active (
    consumer text PRIMARY KEY,
    consumer_digest text NOT NULL,
    consumer_revision bigint NOT NULL,
    provider text NOT NULL,
    provider_digest text NOT NULL,
    provider_revision bigint NOT NULL,
    previous_consumer_digest text,
    previous_provider text,
    previous_provider_digest text,
    FOREIGN KEY (consumer, consumer_digest) REFERENCES component_artifacts(plugin_id, digest),
    FOREIGN KEY (provider, provider_digest) REFERENCES component_artifacts(plugin_id, digest),
    FOREIGN KEY (consumer, previous_consumer_digest) REFERENCES component_artifacts(plugin_id, digest),
    FOREIGN KEY (previous_provider, previous_provider_digest) REFERENCES component_artifacts(plugin_id, digest)
);
