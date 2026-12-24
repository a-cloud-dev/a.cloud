CREATE TABLE plugin_claims (
    plugin_id text NOT NULL REFERENCES plugins (id) ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('path', 'property')),
    value text NOT NULL,
    PRIMARY KEY (kind, value)
);

CREATE INDEX plugin_claims_plugin ON plugin_claims (plugin_id);
