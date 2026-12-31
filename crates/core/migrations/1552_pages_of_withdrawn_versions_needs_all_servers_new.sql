CREATE OR REPLACE VIEW plugin_component_reachable_editions AS
SELECT e.scope, e.plugin_id, e.digest, e.replaced_at, a.manifest_json
FROM plugin_component_earlier_editions e
JOIN plugin_component_scopes s ON s.scope = e.scope
JOIN plugin_component_live_members m
    ON (m.scope, m.generation, m.plugin_id) = (e.scope, s.active_generation, e.plugin_id)
JOIN plugins p ON p.id = e.plugin_id
JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (e.plugin_id, e.digest)
JOIN plugin_component_authorities t ON t.id = a.authority
WHERE p.component_generation = e.plugin_epoch AND t.trusted AND t.generation = e.authority_epoch
  AND NOT EXISTS (
      SELECT FROM plugin_withdrawals w
      WHERE w.registry_id = p.source_registry_id AND w.plugin_id = e.plugin_id
        AND w.version IN ('', a.version) AND w.stops
        AND NOT EXISTS (
            SELECT FROM plugin_withdrawals_met d
            WHERE (d.plugin_id, d.version, d.stops) = (e.plugin_id, a.version, w.stops)
              AND d.overruled_at IS NOT NULL));
