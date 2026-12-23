ALTER TABLE plugin_component_pages
    ADD COLUMN assets_digest text CHECK (assets_digest ~ '^[0-9a-f]{64}$');

CREATE INDEX plugin_component_pages_assets
    ON plugin_component_pages (plugin_id, assets_digest) WHERE assets_digest IS NOT NULL;

CREATE TABLE plugin_component_assets (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    variant text NOT NULL CHECK (variant IN ('sealed', 'open')),
    path text NOT NULL,
    media_type text NOT NULL,
    blob_hash text NOT NULL,
    size bigint NOT NULL CHECK (size >= 0),
    br_blob_hash text,
    br_size bigint,
    PRIMARY KEY (plugin_id, digest, variant, path),
    CHECK ((br_blob_hash IS NULL) = (br_size IS NULL)),
    FOREIGN KEY (plugin_id, digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE
);

CREATE INDEX plugin_component_assets_blob ON plugin_component_assets (blob_hash);
CREATE INDEX plugin_component_assets_br_blob ON plugin_component_assets (br_blob_hash)
    WHERE br_blob_hash IS NOT NULL;

CREATE FUNCTION release_component_asset_blobs() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO dead_blobs (blob, dead_since)
    SELECT blob, extract(epoch FROM now())::bigint
    FROM unnest(ARRAY[OLD.blob_hash, OLD.br_blob_hash]) AS released(blob)
    WHERE blob IS NOT NULL
    ON CONFLICT (blob) DO NOTHING;
    RETURN OLD;
END $$;

CREATE TRIGGER plugin_component_asset_releases_blobs
    AFTER DELETE ON plugin_component_assets FOR EACH ROW
    EXECUTE FUNCTION release_component_asset_blobs();
