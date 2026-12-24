SELECT id, owner_id, uri, display_name, description, color, sync_seq, changes_floor, is_default, created_at
FROM dav_collections
WHERE owner_id = $1 AND uri = ANY($2)
ORDER BY id
FOR UPDATE
