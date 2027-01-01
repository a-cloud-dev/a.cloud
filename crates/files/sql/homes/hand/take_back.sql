WITH RECURSIVE below AS (
    SELECT id, owner_id FROM nodes WHERE owner_id = $1 AND parent_id IS NULL
    UNION ALL
    SELECT n.id, n.owner_id FROM nodes n JOIN below b ON n.parent_id = b.id
)
SELECT id FROM below WHERE owner_id = $2 LIMIT $3
