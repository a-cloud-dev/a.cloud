CREATE TABLE plugin_artwork (
    owner text NOT NULL CHECK (length(owner) BETWEEN 1 AND 160),
    app text NOT NULL CHECK (length(app) BETWEEN 1 AND 128),
    path text NOT NULL CHECK (length(path) BETWEEN 1 AND 512),
    sha256 text NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    blob_hash text NOT NULL CHECK (blob_hash ~ '^[0-9a-f]{64}$'),
    media_type text NOT NULL,
    size bigint NOT NULL CHECK (size >= 0),
    PRIMARY KEY (owner, app, path)
);

CREATE INDEX plugin_artwork_sha256 ON plugin_artwork(sha256);
CREATE INDEX plugin_artwork_blob_hash ON plugin_artwork(blob_hash);

CREATE TRIGGER plugin_artwork_releases_blob
    AFTER DELETE ON plugin_artwork FOR EACH ROW
    EXECUTE FUNCTION release_component_blob();

CREATE FUNCTION drop_registry_artwork() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM plugin_artwork WHERE owner = 'registry:' || OLD.id;
    RETURN OLD;
END $$;

CREATE TRIGGER plugin_registry_drops_artwork
    AFTER DELETE ON plugin_registries FOR EACH ROW
    EXECUTE FUNCTION drop_registry_artwork();

CREATE FUNCTION drop_plugin_artwork() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM plugin_artwork WHERE owner = 'plugin' AND app = OLD.id;
    RETURN OLD;
END $$;

CREATE TRIGGER plugin_drops_artwork
    AFTER DELETE ON plugins FOR EACH ROW
    EXECUTE FUNCTION drop_plugin_artwork();

ALTER TABLE plugin_registries ADD COLUMN sync_error text NOT NULL DEFAULT '';

UPDATE plugin_registries SET cached_index_json = '{}'::jsonb, etag = '', synced_at = NULL;
