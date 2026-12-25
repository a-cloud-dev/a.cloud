DELETE FROM plugin_component_earlier_editions e
WHERE e.scope = $1 AND (
    e.plugin_id = ANY($2)
    OR e.replaced_at <= $3
    OR (SELECT count(*) FROM plugin_component_earlier_editions newer
        WHERE (newer.scope, newer.plugin_id) = (e.scope, e.plugin_id)
          AND newer.replaced_by > e.replaced_by) >= $4)
