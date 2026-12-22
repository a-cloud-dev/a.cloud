WITH held AS MATERIALIZED (
    SELECT r.tenant, r.plugin_id, r.kind, r.resource_id FROM plugin_resources r
    WHERE r.owner_id = $1
    UNION
    SELECT s.tenant, s.plugin_id, s.kind, s.resource_id FROM plugin_resource_shares s
    WHERE s.user_id = $1
       OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)
    UNION
    SELECT r.tenant, r.plugin_id, r.kind, r.resource_id FROM plugin_resources r
    WHERE r.plugin_id = ANY($2)
    UNION
    SELECT r.tenant, r.plugin_id, r.kind, r.resource_id FROM plugin_resources r
    WHERE r.number = ANY($3)
)
SELECT e.id FROM held h
JOIN plugin_search_entries e
    ON e.tenant = h.tenant AND e.plugin_id = h.plugin_id
    AND e.about -> 0 ->> 'kind' = h.kind AND e.about -> 0 ->> 'id' = h.resource_id
WHERE NOT e.plugin_id = ANY($4)
  AND e.plugin_id IN (SELECT m.plugin_id FROM plugin_component_live_members m
      JOIN plugin_component_scopes c
          ON c.scope = m.scope AND c.active_generation = m.generation)
  AND NOT EXISTS (SELECT 1 FROM jsonb_array_elements(e.about) AS wanted
      WHERE NOT EXISTS (SELECT 1 FROM held x
          WHERE x.tenant = e.tenant AND x.plugin_id = e.plugin_id
            AND x.kind = wanted ->> 'kind' AND x.resource_id = wanted ->> 'id'))
