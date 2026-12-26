WITH RECURSIVE down AS (
    SELECT id, 0 AS height FROM nodes WHERE id = $1
    UNION ALL
    SELECT n.id, down.height + 1
    FROM nodes n
    JOIN down ON n.parent_id = down.id
    WHERE n.is_dir AND down.height <= $2
)
SELECT max(height)::bigint FROM down
