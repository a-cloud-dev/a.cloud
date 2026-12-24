SELECT c.id, c.owner_id, c.uri, c.display_name, c.description, c.color,
       c.sync_seq, c.changes_floor, c.is_default, c.created_at,
       u.username AS owner_username, u.display_name AS owner_display_name, s.role
FROM dav_shares s
JOIN dav_collections c ON c.id = s.collection_id
JOIN users u ON u.id = c.owner_id
WHERE c.owner_id <> $1
  AND NOT u.is_disabled
  AND (s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
ORDER BY c.id, s.id
