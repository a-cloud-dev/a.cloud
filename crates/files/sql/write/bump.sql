WITH RECURSIVE up AS (
    SELECT id, parent_id, trashed_at, TRUE AS is_sized
    FROM nodes
    WHERE id = $1
    UNION ALL
    SELECT n.id, n.parent_id, n.trashed_at, up.is_sized AND up.trashed_at IS NULL
    FROM nodes n
    JOIN up ON n.id = up.parent_id
)
UPDATE nodes
SET etag = fresh_etag(),
    size = nodes.size + CASE WHEN up.is_sized THEN $2 ELSE 0 END
FROM up
WHERE nodes.id = up.id
