CREATE TABLE loose_pieces (
    piece text PRIMARY KEY,
    since bigint NOT NULL
);
CREATE INDEX loose_pieces_since ON loose_pieces (since);

CREATE TABLE open_uploads (
    person bigint NOT NULL,
    name text NOT NULL,
    changed_at bigint NOT NULL,
    PRIMARY KEY (person, name)
);
CREATE INDEX open_uploads_changed ON open_uploads (changed_at);

CREATE TABLE upload_pieces (
    person bigint NOT NULL,
    upload text NOT NULL,
    chunk text NOT NULL,
    piece text NOT NULL UNIQUE,
    size bigint NOT NULL,
    hash text NOT NULL,
    PRIMARY KEY (person, upload, chunk),
    FOREIGN KEY (person, upload) REFERENCES open_uploads (person, name)
);
