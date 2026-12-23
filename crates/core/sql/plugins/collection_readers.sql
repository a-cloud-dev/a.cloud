SELECT u.id FROM dav_collections c
JOIN users u ON u.id = ANY($3) AND NOT u.is_disabled
WHERE c.id = $1 AND c.kind = $2
  AND (c.owner_id = u.id OR EXISTS (
        SELECT 1 FROM dav_shares s
        WHERE s.collection_id = c.id AND (s.role <> 'busy' OR $4)
          AND (s.user_id = u.id
               OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = u.id))))
