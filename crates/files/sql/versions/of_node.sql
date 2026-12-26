SELECT id, node_id, blob, size, mtime
FROM versions
WHERE node_id = $1
ORDER BY id DESC
