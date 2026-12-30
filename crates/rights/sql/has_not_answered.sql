r.owner_id IS NULL
AND EXISTS (SELECT 1 FROM plugin_resources_left l WHERE l.number = r.number
    AND l.held_at <= extract(epoch FROM clock_timestamp())::bigint - 7 * 86400)
AND NOT EXISTS (SELECT 1 FROM plugin_resources_kept k WHERE k.number = r.number)
