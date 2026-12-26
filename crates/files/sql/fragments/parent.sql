parent AS NOT MATERIALIZED (
    SELECT n.id, n.owner_id, n.parent_id, {{held}} AS bits
    FROM nodes n
    WHERE n.id = $3
)
