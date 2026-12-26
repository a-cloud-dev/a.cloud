WITH old AS (
    SELECT id, blob, size, mtime, checksum
    FROM nodes
    WHERE id = $1
),
added AS (
    INSERT INTO versions (node_id, blob, size, mtime, checksum)
    SELECT id, blob, size, mtime, checksum
    FROM old
    WHERE blob <> $2
    RETURNING id
),
trimmed AS (
    DELETE FROM versions
    WHERE node_id = $1
      AND EXISTS (SELECT 1 FROM added)
      AND id NOT IN (SELECT id FROM versions WHERE node_id = $1 ORDER BY id DESC LIMIT $6)
    RETURNING id
)
UPDATE nodes
SET blob = $2,
    size = $3,
    mime = $4,
    mtime = $5,
    etag = fresh_etag(),
    modified_by = $8,
    draft_by = $9,
    draft_at = $10,
    checksum = COALESCE($7, CASE WHEN blob = $2 THEN checksum END)
WHERE id = $1
