DELETE FROM plugin_withdrawals_met m
USING plugins p
WHERE p.id = m.plugin_id AND p.source_registry_id = $1
  AND NOT EXISTS (
      SELECT FROM plugin_withdrawals w
      WHERE w.registry_id = $1 AND w.plugin_id = m.plugin_id
        AND w.version IN ('', m.version) AND w.stops = m.stops)
