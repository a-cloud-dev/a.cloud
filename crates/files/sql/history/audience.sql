WITH RECURSIVE up AS (
    SELECT id, parent_id, owner_id FROM nodes WHERE id = $1
    UNION ALL
    SELECT n.id, n.parent_id, n.owner_id FROM nodes n JOIN up ON n.id = up.parent_id
),
near AS (
    SELECT owner_id AS person FROM up WHERE id = $1
    UNION
    SELECT s.user_id FROM shares s JOIN up ON s.node_id = up.id WHERE s.user_id IS NOT NULL
    UNION
    SELECT m.user_id
    FROM shares s
    JOIN up ON s.node_id = up.id
    JOIN group_members m ON m.group_id = s.group_id
)
SELECT person, held FROM (
    SELECT near.person,
        CASE WHEN owns(near.person, n.id, n.owner_id) THEN 31 ELSE share_bits(near.person, $1, $3) END AS held
    FROM near
    JOIN nodes n ON n.id = $1
    WHERE near.person <> $2
) seen
WHERE held <> 0
