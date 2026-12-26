WITH moved AS (
    UPDATE nodes SET owner_id = $2 WHERE owner_id = $1 AND parent_id IS NOT NULL RETURNING id
)
SELECT count(*)::bigint FROM moved
