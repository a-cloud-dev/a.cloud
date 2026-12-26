WITH
{{my_shares}},
{{parent}},
page AS (
    SELECT c.id
    FROM nodes c
    WHERE c.parent_id = $3 AND c.trashed_at IS NULL AND c.name COLLATE "C" > $4
    ORDER BY c.name COLLATE "C"
    LIMIT $5
),
{{children}}

UNION ALL

{{mounts}}
