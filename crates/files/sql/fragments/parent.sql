parent AS MATERIALIZED (
    SELECT n.id, n.owner_id, n.parent_id, {{held}} AS bits,
        CASE WHEN {{waits}} THEN home_of(n.id) END AS home
    FROM nodes n
    WHERE n.id = $3
)
