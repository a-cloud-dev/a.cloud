ALTER TABLE plugins DROP CONSTRAINT plugins_runtime_check;
ALTER TABLE plugins ADD CONSTRAINT plugins_runtime_check
    CHECK (runtime IN ('wasm', 'http', 'builtin', 'component'));
ALTER TABLE plugins
    ADD COLUMN component_generation bigint NOT NULL DEFAULT 0,
    ADD COLUMN component_revision bigint NOT NULL DEFAULT 0;

CREATE FUNCTION guard_component_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.runtime IS DISTINCT FROM OLD.runtime
        AND (NEW.runtime = 'component' OR OLD.runtime = 'component') THEN
        RAISE EXCEPTION 'cannot change component identity runtime' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.runtime = 'component' AND
        (NEW.enabled, NEW.status) IS DISTINCT FROM (OLD.enabled, OLD.status) THEN
        NEW.component_generation := OLD.component_generation + 1;
        NEW.component_revision := OLD.component_revision + 1;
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

CREATE TABLE plugin_component_artifacts (
    plugin_id text NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    digest text NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    version text NOT NULL CHECK (length(version) BETWEEN 1 AND 32),
    blob_hash text NOT NULL CHECK (blob_hash ~ '^[0-9a-f]{64}$'),
    authority text NOT NULL REFERENCES plugin_component_authorities(id) ON DELETE RESTRICT,
    PRIMARY KEY (plugin_id, digest),
    UNIQUE (plugin_id, version)
);

CREATE INDEX plugin_component_artifacts_blob_hash ON plugin_component_artifacts(blob_hash);

CREATE TABLE plugin_component_approvals (
    consumer text NOT NULL,
    consumer_digest text NOT NULL,
    provider text NOT NULL,
    provider_digest text NOT NULL,
    interface_id text NOT NULL CHECK (length(interface_id) BETWEEN 1 AND 180),
    PRIMARY KEY (consumer, consumer_digest, provider, provider_digest, interface_id),
    FOREIGN KEY (consumer, consumer_digest) REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE,
    FOREIGN KEY (provider, provider_digest) REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE,
    CHECK (consumer <> provider)
);

CREATE TABLE plugin_component_active (
    activation_epoch bigint GENERATED ALWAYS AS IDENTITY,
    consumer text NOT NULL,
    consumer_digest text NOT NULL,
    provider text NOT NULL,
    provider_digest text NOT NULL,
    interface_id text NOT NULL,
    consumer_generation bigint NOT NULL,
    provider_generation bigint NOT NULL,
    consumer_authority_generation bigint NOT NULL,
    provider_authority_generation bigint NOT NULL,
    PRIMARY KEY (consumer, interface_id),
    FOREIGN KEY (consumer, consumer_digest, provider, provider_digest, interface_id)
        REFERENCES plugin_component_approvals ON DELETE CASCADE
);

CREATE VIEW plugin_component_current AS
SELECT a.consumer, a.consumer_digest, a.provider, a.provider_digest, a.interface_id,
       ca.blob_hash AS consumer_blob_hash, pa.blob_hash AS provider_blob_hash, a.activation_epoch
FROM plugin_component_active a
JOIN plugins c ON c.id = a.consumer
JOIN plugins p ON p.id = a.provider
JOIN plugin_component_artifacts ca ON (ca.plugin_id, ca.digest) = (a.consumer, a.consumer_digest)
JOIN plugin_component_artifacts pa ON (pa.plugin_id, pa.digest) = (a.provider, a.provider_digest)
JOIN plugin_component_authorities ct ON ct.id = ca.authority
JOIN plugin_component_authorities pt ON pt.id = pa.authority
WHERE c.runtime = 'component' AND p.runtime = 'component'
  AND c.enabled AND p.enabled AND c.status = 'active' AND p.status = 'active'
  AND ct.trusted AND pt.trusted
  AND (c.component_generation, p.component_generation, ct.generation, pt.generation) =
      (a.consumer_generation, a.provider_generation,
       a.consumer_authority_generation, a.provider_authority_generation);
