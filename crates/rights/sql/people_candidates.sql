SELECT ARRAY(
    SELECT u.id FROM users u
    WHERE u.id > $5 AND NOT u.is_disabled
      AND (u.id = r.owner_id OR EXISTS (
          SELECT 1 FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = u.id
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = u.id))))
    ORDER BY u.id LIMIT $6)
FROM plugin_resources r
WHERE r.tenant = $1 AND r.plugin_id = $2 AND r.kind = $3 AND r.resource_id = $4
