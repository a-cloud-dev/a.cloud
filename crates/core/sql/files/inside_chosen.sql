WITH RECURSIVE up AS (
    SELECT id AS chosen, parent_id FROM nodes WHERE id = ANY($1)
    UNION ALL
    SELECT up.chosen, n.parent_id FROM up JOIN nodes n ON n.id = up.parent_id
    WHERE up.parent_id <> ALL($1)
)
SELECT DISTINCT chosen FROM up WHERE parent_id = ANY($1)
