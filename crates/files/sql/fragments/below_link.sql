below AS (
    SELECT a.id, a.id AS up_id, a.parent_id
    FROM nodes a
    WHERE a.id = ANY($3) AND node_is_reachable(a.id)
    UNION ALL
    SELECT b.id, p.id, p.parent_id
    FROM below b
    JOIN nodes p ON p.id = b.parent_id
),
inside AS (
    SELECT b.id, link.permissions
    FROM below b
    JOIN link ON link.node_id = b.up_id
)
