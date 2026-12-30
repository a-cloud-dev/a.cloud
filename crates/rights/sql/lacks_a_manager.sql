r.owner_id IS NULL
AND NOT EXISTS (SELECT 1 FROM plugin_resources_left l WHERE l.number = r.number
    AND (l.held_at IS NULL
         OR l.held_at > extract(epoch FROM clock_timestamp())::bigint - 7 * 86400))
AND (r.shared OR EXISTS (SELECT 1 FROM plugin_resource_shares s
    WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
          = (r.tenant, r.plugin_id, r.kind, r.resource_id)))
