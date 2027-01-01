WITH handed AS (
    UPDATE versions SET owner_id = $2 WHERE node_id = ANY($1) RETURNING size
)
SELECT COALESCE(sum(size), 0)::bigint FROM handed
