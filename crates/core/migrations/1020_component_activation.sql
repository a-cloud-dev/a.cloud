ALTER TABLE plugins DROP CONSTRAINT plugins_runtime_check;
ALTER TABLE plugins ADD CONSTRAINT plugins_runtime_check
    CHECK (runtime IN ('wasm', 'http', 'builtin', 'component'));
ALTER TABLE plugins ADD COLUMN component_generation bigint NOT NULL DEFAULT 0;

CREATE FUNCTION guard_component_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.runtime IS DISTINCT FROM OLD.runtime
        AND (NEW.runtime = 'component' OR OLD.runtime = 'component') THEN
        RAISE EXCEPTION 'cannot change component identity runtime' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.runtime = 'component' AND
        (NEW.enabled, NEW.status) IS DISTINCT FROM (OLD.enabled, OLD.status) THEN
        NEW.component_generation := OLD.component_generation + 1;
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER plugin_component_identity_guard
    BEFORE UPDATE ON plugins FOR EACH ROW
    WHEN (OLD.runtime = 'component' OR NEW.runtime = 'component')
    EXECUTE FUNCTION guard_component_identity();

CREATE TABLE plugin_component_authorities (
    id text PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 160),
    trusted boolean NOT NULL DEFAULT false,
    generation bigint NOT NULL DEFAULT 0
);

CREATE TABLE plugin_component_publishers (
    plugin_id text PRIMARY KEY REFERENCES plugins(id) ON DELETE CASCADE,
    authority text NOT NULL REFERENCES plugin_component_authorities(id) ON DELETE RESTRICT,
    UNIQUE (plugin_id, authority)
);

CREATE TABLE plugin_component_artifacts (
    plugin_id text NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    digest text NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    version text NOT NULL CHECK (length(version) BETWEEN 1 AND 32),
    blob_hash text NOT NULL CHECK (blob_hash ~ '^[0-9a-f]{64}$'),
    authority text NOT NULL,
    manifest_json jsonb NOT NULL CHECK (jsonb_typeof(manifest_json) = 'object'),
    PRIMARY KEY (plugin_id, digest),
    UNIQUE (plugin_id, version),
    FOREIGN KEY (plugin_id, authority)
        REFERENCES plugin_component_publishers(plugin_id, authority)
);

CREATE INDEX plugin_component_artifacts_blob_hash ON plugin_component_artifacts(blob_hash);

CREATE FUNCTION release_component_blob() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO dead_blobs (blob, dead_since)
    VALUES (OLD.blob_hash, extract(epoch FROM now())::bigint)
    ON CONFLICT (blob) DO NOTHING;
    RETURN OLD;
END $$;

CREATE TRIGGER plugin_component_artifact_releases_blob
    AFTER DELETE ON plugin_component_artifacts FOR EACH ROW
    EXECUTE FUNCTION release_component_blob();

CREATE TABLE plugin_component_imports (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    interface_id text NOT NULL CHECK (length(interface_id) BETWEEN 1 AND 180),
    required boolean NOT NULL,
    PRIMARY KEY (plugin_id, digest, interface_id),
    FOREIGN KEY (plugin_id, digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE
);

CREATE TABLE plugin_component_exports (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    interface_id text NOT NULL CHECK (length(interface_id) BETWEEN 1 AND 180),
    PRIMARY KEY (plugin_id, digest, interface_id),
    FOREIGN KEY (plugin_id, digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE
);

CREATE TABLE plugin_component_scopes (
    scope text PRIMARY KEY CHECK (scope ~ '^[a-z0-9_-]{1,64}$'),
    revision bigint NOT NULL DEFAULT 0,
    active_generation bigint NOT NULL DEFAULT 0,
    approval_serial bigint NOT NULL DEFAULT 0
);

CREATE TABLE plugin_component_approvals (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    consumer text NOT NULL,
    consumer_digest text NOT NULL,
    interface_id text NOT NULL,
    provider text NOT NULL,
    provider_digest text NOT NULL,
    serial bigint NOT NULL,
    PRIMARY KEY (scope, consumer, consumer_digest, interface_id, provider, provider_digest),
    FOREIGN KEY (consumer, consumer_digest, interface_id)
        REFERENCES plugin_component_imports(plugin_id, digest, interface_id) ON DELETE CASCADE,
    FOREIGN KEY (provider, provider_digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE,
    CHECK (consumer <> provider)
);

CREATE TABLE plugin_component_generations (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    generation bigint NOT NULL CHECK (generation > 0),
    rollback_of bigint,
    created_at bigint NOT NULL,
    created_by bigint,
    PRIMARY KEY (scope, generation)
);

CREATE TABLE plugin_component_members (
    scope text NOT NULL,
    generation bigint NOT NULL,
    plugin_id text NOT NULL,
    digest text NOT NULL,
    position integer NOT NULL,
    plugin_epoch bigint NOT NULL,
    authority_epoch bigint NOT NULL,
    PRIMARY KEY (scope, generation, plugin_id),
    FOREIGN KEY (scope, generation)
        REFERENCES plugin_component_generations ON DELETE CASCADE,
    FOREIGN KEY (plugin_id, digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE RESTRICT
);

CREATE INDEX plugin_component_members_artifact ON plugin_component_members(plugin_id, digest);

CREATE TABLE plugin_component_edges (
    scope text NOT NULL,
    generation bigint NOT NULL,
    consumer text NOT NULL,
    interface_id text NOT NULL,
    provider text NOT NULL,
    provider_export text NOT NULL,
    required boolean NOT NULL,
    approval_serial bigint NOT NULL,
    PRIMARY KEY (scope, generation, consumer, interface_id),
    FOREIGN KEY (scope, generation, consumer)
        REFERENCES plugin_component_members ON DELETE CASCADE,
    FOREIGN KEY (scope, generation, provider)
        REFERENCES plugin_component_members ON DELETE CASCADE
);

CREATE TABLE plugin_component_revoked_edges (
    scope text NOT NULL,
    generation bigint NOT NULL,
    consumer text NOT NULL,
    interface_id text NOT NULL,
    PRIMARY KEY (scope, generation, consumer, interface_id),
    FOREIGN KEY (scope, generation, consumer, interface_id)
        REFERENCES plugin_component_edges ON DELETE CASCADE
);

CREATE FUNCTION refuse_component_generation_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'deployment generations and publishers are immutable' USING ERRCODE = 'check_violation';
END $$;

CREATE TRIGGER plugin_component_generations_immutable
    BEFORE UPDATE ON plugin_component_generations
    FOR EACH ROW EXECUTE FUNCTION refuse_component_generation_change();
CREATE TRIGGER plugin_component_members_immutable
    BEFORE UPDATE ON plugin_component_members
    FOR EACH ROW EXECUTE FUNCTION refuse_component_generation_change();
CREATE TRIGGER plugin_component_edges_immutable
    BEFORE UPDATE ON plugin_component_edges
    FOR EACH ROW EXECUTE FUNCTION refuse_component_generation_change();

CREATE TRIGGER plugin_component_publishers_immutable
    BEFORE UPDATE ON plugin_component_publishers
    FOR EACH ROW EXECUTE FUNCTION refuse_component_generation_change();

CREATE VIEW plugin_component_live_members AS
SELECT m.scope, m.generation, m.plugin_id, m.digest, a.blob_hash, a.manifest_json
FROM plugin_component_members m
JOIN plugins p ON p.id = m.plugin_id
JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (m.plugin_id, m.digest)
JOIN plugin_component_authorities t ON t.id = a.authority
WHERE p.runtime = 'component' AND p.enabled AND p.status = 'active'
  AND p.component_generation = m.plugin_epoch
  AND t.trusted AND t.generation = m.authority_epoch;

CREATE TABLE plugin_component_grants (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    plugin_id text NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    capability text NOT NULL CHECK (length(capability) BETWEEN 1 AND 160),
    resource text NOT NULL CHECK (length(resource) <= 512),
    granted_by bigint,
    granted_at bigint NOT NULL,
    PRIMARY KEY (scope, plugin_id, capability, resource)
);

CREATE TABLE plugin_component_denials (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    consumer text NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    interface_id text NOT NULL,
    noted_at bigint NOT NULL,
    PRIMARY KEY (scope, consumer, interface_id)
);
