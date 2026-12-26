SELECT EXISTS (
    SELECT 1
    FROM plugin_component_live_members m
    JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3
      AND g.capability = $4 AND g.resource IN ('', $5)
      AND COALESCE(
          CASE WHEN $4 = 'http' THEN m.manifest_json -> 'capabilities' -> 'http' ? $5
               WHEN $4 IN ('inbound', 'inbound-plain') THEN EXISTS (
                   SELECT 1 FROM jsonb_array_elements(m.manifest_json -> 'ports') p
                   WHERE p ->> 'port' = $5
                     AND (p ->> 'encryption' = 'always') = ($4 = 'inbound'))
               WHEN $4 IN ('outbound', 'outbound-any', 'lookups') THEN EXISTS (
                   SELECT 1 FROM plugin_outgoing(m.manifest_json) o
                   WHERE (o.capability, o.resource) = ($4, $5) AND g.resource = $5)
               WHEN $4 = 'signing' THEN g.resource = $5 AND m.manifest_json -> 'signing' ? $5
               ELSE m.manifest_json -> 'capabilities' -> 'scopes' ? $4 END,
          false))
