SELECT r.number FROM plugin_resources r
WHERE r.number > $1 AND ($2::bigint IS NULL OR r.number = $2)
  AND (EXISTS (SELECT 1 FROM plugin_resources_left l WHERE l.number = r.number)
       OR (r.owner_id IS NULL AND NOT r.shared AND NOT EXISTS (
           SELECT 1 FROM plugin_resource_shares s
           WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                 = (r.tenant, r.plugin_id, r.kind, r.resource_id))))
  AND NOT EXISTS (SELECT 1 FROM plugin_resources_kept k
                  WHERE k.number = r.number
                    AND (k.decided IS DISTINCT FROM 'given' OR r.owner_id IS NOT NULL
                         OR NOT EXISTS (SELECT 1 FROM plugins p WHERE p.id = r.plugin_id)))
  AND NOT EXISTS (SELECT 1 FROM plugin_resources_left l WHERE l.number = r.number AND l.is_held
                  AND r.owner_id IS NULL)
  AND NOT EXISTS (
      SELECT 1 FROM plugin_resources_left l
      JOIN plugin_work w ON w.payload -> 'subject' ->> 'id' = l.person::text
      WHERE l.number = r.number AND w.name = 'person.removed' AND w.failed_at IS NULL
        AND ((w.kind = 'published' AND w.plugin_id = 'platform')
             OR (w.kind = 'event' AND w.plugin_id = r.plugin_id
                 AND w.payload ->> 'source' = 'platform')))
ORDER BY r.number LIMIT $3
