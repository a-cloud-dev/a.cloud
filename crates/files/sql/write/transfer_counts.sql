UPDATE users
SET node_count = node_count + CASE WHEN id = $1 THEN $3 ELSE -$3 END,
    version_bytes = version_bytes + CASE WHEN id = $1 THEN $4 ELSE -$4 END
WHERE id IN ($1, $2)
