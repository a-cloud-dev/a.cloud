SELECT EXISTS (
    SELECT 1
    FROM plugin_component_artifacts a
    JOIN plugin_component_authorities t ON t.id = a.authority AND t.trusted
    WHERE a.plugin_id = $1 AND a.digest = $2
      AND COALESCE(
          CASE
              WHEN $3 = 'read-all' THEN EXISTS (
                  SELECT 1
                  FROM jsonb_array_elements(a.manifest_json -> 'reads_all') r
                  WHERE r -> 'kinds' ? $4)
              WHEN $3 IN ('inbound', 'inbound-plain') THEN EXISTS (
                  SELECT 1 FROM jsonb_array_elements(a.manifest_json -> 'ports') p
                  WHERE p ->> 'port' = $4
                    AND (p ->> 'encryption' = 'always') = ($3 = 'inbound'))
              WHEN $3 IN ('outbound', 'outbound-any', 'lookups') THEN EXISTS (
                  SELECT 1 FROM plugin_outgoing(a.manifest_json) o
                  WHERE (o.capability, o.resource) = ($3, $4))
              WHEN $3 = 'serve' THEN
                  a.manifest_json -> 'serves' @> jsonb_build_array(jsonb_build_object('path', $4::text))
              WHEN $3 = 'signing' THEN
                  a.manifest_json -> 'signing' ? $4
                  AND NOT a.manifest_json -> 'signing' -> $4 ? 'kind'
              WHEN $3 = 'own-signing' THEN a.manifest_json -> 'signing' -> $4 ? 'kind'
              WHEN $3 <> 'http' THEN a.manifest_json -> 'capabilities' -> 'scopes' ? $3
              WHEN $4 = '' THEN
                  jsonb_array_length(a.manifest_json -> 'capabilities' -> 'http') > 0
              ELSE a.manifest_json -> 'capabilities' -> 'http' ? $4
          END,
          false))
