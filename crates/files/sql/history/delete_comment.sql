WITH gone AS (
    DELETE FROM file_comments
    WHERE id = $1 AND node_id = $2 AND ($3 OR author_id = $4)
    RETURNING id
)
SELECT EXISTS (SELECT 1 FROM gone)
FROM file_comments
WHERE id = $1 AND node_id = $2
