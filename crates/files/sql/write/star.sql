WITH access AS (
    SELECT n.id
    FROM nodes n
    WHERE n.id = ANY($2)
      AND (owns($1, n.id, n.owner_id) OR share_bits($1, n.id, $3) & 1 = 1)
),
added AS (
    INSERT INTO stars (user_id, node_id)
    SELECT $1, id FROM access
    ON CONFLICT DO NOTHING
)
SELECT ARRAY(SELECT id FROM access)
