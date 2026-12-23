SELECT c.id, c.owner_id, c.kind, c.uri, c.display_name, c.description, c.color, c.timezone,
       c.components, c.sync_seq, c.changes_floor, c.is_default, c.created_at,
       u.username AS owner_username, u.display_name AS owner_display_name,
       ARRAY(SELECT s.role FROM dav_shares s
             WHERE s.collection_id = c.id
               AND (s.user_id = $1
                    OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))) AS roles
FROM dav_collections c
JOIN users u ON u.id = c.owner_id
WHERE NOT u.is_disabled
  AND ($2::bigint[] IS NULL OR c.id = ANY($2))
  AND ($3::text IS NULL OR c.kind = $3)
  AND (c.owner_id = $1 OR c.id IN (
        SELECT s.collection_id FROM dav_shares s
        WHERE s.user_id = $1
           OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)))
ORDER BY c.owner_id <> $1, c.is_default DESC, lower(c.display_name), c.id
