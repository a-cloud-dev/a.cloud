WITH moved AS (
    UPDATE versions SET owner_id = $2 WHERE owner_id = $1 RETURNING size
)
SELECT COALESCE(sum(size), 0)::bigint FROM moved
