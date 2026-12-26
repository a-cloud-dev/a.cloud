WITH old AS (
    SELECT blob FROM nodes WHERE id = $1
)
UPDATE nodes
SET blob = $2,
    size = $3,
    mime = $4,
    mtime = $5,
    etag = fresh_etag(),
    modified_by = $7,
    checksum = $6,
    draft_by = $7,
    draft_at = $8
WHERE id = $1
RETURNING (SELECT blob FROM old)
