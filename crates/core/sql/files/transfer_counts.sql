UPDATE file_counts
SET nodes = nodes + CASE WHEN owner_id = $1 THEN $3 ELSE -$3 END,
    version_bytes = version_bytes + CASE WHEN owner_id = $1 THEN $4 ELSE -$4 END
WHERE owner_id IN ($1, $2)
