SELECT id, owner_id, uri, display_name, description, color, sync_seq, changes_floor, is_default, created_at
FROM dav_collections
WHERE owner_id = $1
ORDER BY is_default DESC, uri
