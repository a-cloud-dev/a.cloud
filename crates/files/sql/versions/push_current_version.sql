WITH pushed AS (
    INSERT INTO versions (node_id, blob, size, mtime, checksum)
    SELECT id, blob, size, mtime, checksum
    FROM nodes
    WHERE id = $1 AND blob <> $2
    RETURNING id
)
DELETE FROM versions
WHERE node_id = $1
  AND id NOT IN (SELECT id FROM versions WHERE node_id = $1 ORDER BY id DESC LIMIT $3)
  AND EXISTS (SELECT 1 FROM pushed)
