CREATE TABLE plugin_component_refusals (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    plugin_id text NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('permission', 'connection', 'event')),
    subject text NOT NULL,
    object text NOT NULL,
    PRIMARY KEY (scope, plugin_id, kind, subject, object)
);
