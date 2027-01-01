ALTER TABLE plugin_component_artifacts
    ADD COLUMN author_key TEXT CHECK (author_key ~ '^[0-9a-f]{64}$');

ALTER TABLE plugin_author_keys ADD COLUMN is_disputed BOOLEAN NOT NULL DEFAULT false;
