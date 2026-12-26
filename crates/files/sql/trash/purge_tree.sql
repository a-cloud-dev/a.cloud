WITH RECURSIVE doomed AS (
    SELECT id FROM nodes WHERE id = $1
    UNION ALL
    SELECT n.id FROM nodes n JOIN doomed ON n.parent_id = doomed.id
)
DELETE FROM nodes WHERE id = ANY(ARRAY(SELECT id FROM doomed))
