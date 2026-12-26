SELECT count(*)
FROM (
    WITH RECURSIVE sub AS (
        SELECT id FROM nodes WHERE id = $1
        UNION ALL
        SELECT n.id FROM nodes n JOIN sub ON n.parent_id = sub.id WHERE n.trashed_at IS NULL
    )
    SELECT 1 FROM sub LIMIT $2
) counted
