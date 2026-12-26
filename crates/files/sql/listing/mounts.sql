WITH
{{my_shares}},
parent AS NOT MATERIALIZED (
    SELECT p.id, p.owner_id, p.parent_id
    FROM nodes p
    WHERE p.owner_id = $1 AND p.parent_id IS NULL
)
{{mounts}}
