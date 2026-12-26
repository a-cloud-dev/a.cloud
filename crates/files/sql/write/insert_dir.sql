INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at, modified_by)
VALUES ($1, $2, $3, TRUE, $4, fresh_etag(), $5, $5, $6)
RETURNING id
