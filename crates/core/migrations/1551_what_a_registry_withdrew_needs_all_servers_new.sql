ALTER TABLE plugin_registries
    ADD COLUMN index_made_at BIGINT CHECK (index_made_at >= 0),
    ADD COLUMN index_etag TEXT NOT NULL DEFAULT '',
    ADD COLUMN date_told_at BIGINT,
    ADD COLUMN silence_told_at BIGINT,
    ADD COLUMN placed_at BIGINT NOT NULL DEFAULT extract(epoch FROM now())::bigint;

CREATE TABLE plugin_withdrawals (
    registry_id TEXT NOT NULL REFERENCES plugin_registries(id) ON DELETE CASCADE,
    plugin_id TEXT NOT NULL,
    version TEXT NOT NULL,
    stops BOOLEAN NOT NULL,
    reasons JSONB NOT NULL,
    PRIMARY KEY (registry_id, plugin_id, version)
);

CREATE TABLE plugin_withdrawals_met (
    plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    stops BOOLEAN NOT NULL,
    reasons JSONB NOT NULL,
    met_at BIGINT NOT NULL,
    overruled_at BIGINT,
    overruled_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    PRIMARY KEY (plugin_id, version, stops)
);

CREATE INDEX plugin_withdrawals_met_overruled_by
    ON plugin_withdrawals_met (overruled_by) WHERE overruled_by IS NOT NULL;

CREATE VIEW plugin_withdrawals_in_effect AS
SELECT DISTINCT ON (running.id)
    running.id AS plugin_id, running.version, running.manifest_json, w.registry_id, w.stops, w.reasons
FROM (
    SELECT p.id, p.source_registry_id, p.manifest_json, COALESCE(a.version, p.version) AS version
    FROM plugins p
    LEFT JOIN plugin_component_scopes s ON s.scope = 'default'
    LEFT JOIN plugin_component_members m
        ON (m.scope, m.generation) = (s.scope, s.active_generation) AND m.plugin_id = p.id
    LEFT JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (m.plugin_id, m.digest)
    WHERE p.runtime = 'component'
) running
JOIN plugin_withdrawals w
    ON w.registry_id = running.source_registry_id AND w.plugin_id = running.id
    AND w.version IN ('', running.version)
ORDER BY running.id, w.stops DESC, w.version DESC;

CREATE FUNCTION registries_start_anew(accepted_before JSONB) RETURNS VOID LANGUAGE sql AS $$
    UPDATE plugin_registries SET index_etag = '', sync_error = 'registry_restored',
        synced_at = LEAST(synced_at, extract(epoch FROM now())::bigint - 3601)
    WHERE synced_at IS NOT NULL;
    UPDATE plugin_registries r SET index_made_at = GREATEST(r.index_made_at, before.index_made_at)
    FROM jsonb_to_recordset(accepted_before)
        AS before(id TEXT, public_key_ed25519 TEXT, index_made_at BIGINT)
    WHERE (r.id, r.public_key_ed25519) = (before.id, before.public_key_ed25519);
$$;
