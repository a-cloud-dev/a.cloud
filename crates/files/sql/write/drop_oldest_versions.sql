WITH ranked AS (
    SELECT id, sum(size) OVER (ORDER BY id) - size AS before
    FROM versions
    WHERE owner_id = $1
)
DELETE FROM versions
WHERE id IN (SELECT id FROM ranked WHERE before < $2)
