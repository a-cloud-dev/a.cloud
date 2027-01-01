DELETE FROM plugin_withdrawals_met m
USING plugins p
WHERE p.id = m.plugin_id AND p.source_registry_id = $1
  AND ROW(m.stops, m.reasons) IS DISTINCT FROM (
      SELECT ROW(w.stops, w.reasons) FROM plugin_withdrawals w
      WHERE w.registry_id = $1 AND w.plugin_id = m.plugin_id AND w.version IN ('', m.version)
      ORDER BY w.stops DESC, w.version DESC
      LIMIT 1)
