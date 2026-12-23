ALTER TABLE plugin_file_grants ADD COLUMN by_opening boolean NOT NULL DEFAULT false;

CREATE TABLE plugin_open_defaults (
    tenant text NOT NULL,
    person_id bigint REFERENCES users(id) ON DELETE CASCADE,
    extension text NOT NULL,
    plugin_id text NOT NULL,
    UNIQUE NULLS NOT DISTINCT (tenant, person_id, extension)
);
