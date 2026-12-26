INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at, checksum, modified_by)
VALUES ($1, $2, $3, FALSE, $4, $5, $6, fresh_etag(), $7, $8, $9, $10)
RETURNING id
