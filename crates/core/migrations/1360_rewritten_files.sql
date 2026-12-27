CREATE TABLE plugin_rewrites (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    person_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    bytes bigint NOT NULL CHECK (bytes >= 0),
    written_at bigint NOT NULL,
    renewed_at bigint
);

CREATE INDEX plugin_rewrites_person ON plugin_rewrites (person_id, written_at);
