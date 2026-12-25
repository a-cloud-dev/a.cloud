CREATE TABLE plugin_component_earlier_editions (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    plugin_id text NOT NULL,
    digest text NOT NULL,
    replaced_by bigint NOT NULL,
    replaced_at bigint NOT NULL,
    plugin_epoch bigint NOT NULL,
    authority_epoch bigint NOT NULL,
    PRIMARY KEY (scope, plugin_id, digest),
    FOREIGN KEY (plugin_id, digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE
);

CREATE VIEW plugin_component_reachable_editions AS
SELECT e.scope, e.plugin_id, e.digest, e.replaced_at, a.manifest_json
FROM plugin_component_earlier_editions e
JOIN plugin_component_scopes s ON s.scope = e.scope
JOIN plugin_component_live_members m
    ON (m.scope, m.generation, m.plugin_id) = (e.scope, s.active_generation, e.plugin_id)
JOIN plugins p ON p.id = e.plugin_id
JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (e.plugin_id, e.digest)
JOIN plugin_component_authorities t ON t.id = a.authority
WHERE p.component_generation = e.plugin_epoch
  AND t.trusted AND t.generation = e.authority_epoch;
