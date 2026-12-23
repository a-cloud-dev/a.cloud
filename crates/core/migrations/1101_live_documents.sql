CREATE TABLE plugin_live_documents (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    version bigint NOT NULL DEFAULT 0,
    snapshot text,
    snapshot_version bigint NOT NULL DEFAULT 0,
    snapshot_by bigint,
    previous text,
    previous_version bigint,
    previous_by bigint,
    previous_until bigint,
    bytes bigint NOT NULL DEFAULT 0,
    PRIMARY KEY (tenant, plugin_id, kind, resource_id)
);

CREATE TABLE plugin_live_ops (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    seq bigint NOT NULL,
    person bigint NOT NULL,
    batch text NOT NULL,
    data text NOT NULL,
    PRIMARY KEY (tenant, plugin_id, kind, resource_id, seq),
    FOREIGN KEY (tenant, plugin_id, kind, resource_id)
        REFERENCES plugin_live_documents ON DELETE CASCADE
);

CREATE INDEX plugin_live_ops_batch
    ON plugin_live_ops (tenant, plugin_id, kind, resource_id, person, batch);

CREATE UNLOGGED TABLE plugin_live_members (
    member text PRIMARY KEY,
    stream text NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    person bigint NOT NULL,
    digest text NOT NULL,
    state text,
    seen_at bigint NOT NULL
);

CREATE INDEX plugin_live_members_room
    ON plugin_live_members (tenant, plugin_id, kind, resource_id);
CREATE INDEX plugin_live_members_stream ON plugin_live_members (stream);

CREATE FUNCTION release_live_document() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM plugin_live_documents
    WHERE tenant = OLD.tenant AND plugin_id = OLD.plugin_id
      AND kind = OLD.kind AND resource_id = OLD.resource_id;
    RETURN OLD;
END $$;

CREATE TRIGGER plugin_resource_releases_live_document
    AFTER DELETE ON plugin_resources FOR EACH ROW
    EXECUTE FUNCTION release_live_document();
