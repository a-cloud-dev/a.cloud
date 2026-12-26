WITH
{{my_shares}},
{{parent}},
page AS (
    SELECT c.id
    FROM nodes c
    WHERE c.parent_id = $3 AND c.trashed_at IS NULL AND c.id = ANY($4)
),
{{children}}
