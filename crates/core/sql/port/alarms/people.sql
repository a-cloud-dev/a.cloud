SELECT c.owner_id FROM dav_collections c WHERE c.id = $1
UNION
SELECT coalesce(s.user_id, m.user_id) FROM dav_shares s
LEFT JOIN group_members m ON m.group_id = s.group_id
WHERE s.collection_id = $1 AND s.role IN ('edit', 'manage')
  AND coalesce(s.user_id, m.user_id) IS NOT NULL
