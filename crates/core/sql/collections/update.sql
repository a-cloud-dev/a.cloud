UPDATE dav_collections
SET display_name = $2, description = $3, color = $4
WHERE id = $1
RETURNING id, owner_id, uri, display_name, description, color, sync_seq, changes_floor, is_default, created_at
