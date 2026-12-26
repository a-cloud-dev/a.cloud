DELETE FROM versions
WHERE id = $1 AND node_id = $2
RETURNING id, node_id, blob, size, mtime, checksum
