INSERT INTO dav_collections (owner_id, uri, display_name, description, color, created_at)
VALUES ($1, $2, $3, $4, $5, $6)
RETURNING id, owner_id, uri, display_name, description, color, sync_seq, changes_floor, is_default, created_at
