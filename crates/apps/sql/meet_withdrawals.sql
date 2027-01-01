WITH met AS (
    INSERT INTO plugin_withdrawals_met (plugin_id, version, stops, reasons, met_at)
    SELECT plugin_id, version, stops, reasons, $2 FROM plugin_withdrawals_in_effect
    WHERE registry_id = $1
    ON CONFLICT (plugin_id, version, stops) DO NOTHING
    RETURNING plugin_id, version, stops
)
SELECT e.plugin_id, e.version, e.stops, e.reasons, e.manifest_json, r.name AS registry
FROM met
JOIN plugin_withdrawals_in_effect e USING (plugin_id, version, stops)
JOIN plugin_registries r ON r.id = e.registry_id
ORDER BY e.plugin_id
