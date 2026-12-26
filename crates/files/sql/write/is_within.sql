WITH RECURSIVE up AS (
    SELECT id, parent_id FROM nodes WHERE id = $1
    UNION ALL
    SELECT n.id, n.parent_id FROM nodes n JOIN up ON n.id = up.parent_id
)
SELECT EXISTS (SELECT 1 FROM up WHERE id = $2)
