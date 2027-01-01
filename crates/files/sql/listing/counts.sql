WITH
{{my_shares}},
folder AS MATERIALIZED (
    SELECT n.id, n.parent_id IS NULL AND n.owner_id = $1 AS is_home, {{held}} AS bits
    FROM nodes n
    WHERE n.id = ANY($3) AND n.is_dir
)
SELECT
    f.id,
    count(x.is_dir) FILTER (WHERE x.is_dir) AS folders,
    count(x.is_dir) FILTER (WHERE NOT x.is_dir) AS files
FROM folder f
LEFT JOIN LATERAL (
    SELECT c.is_dir
    FROM nodes c
    WHERE c.parent_id = f.id AND c.trashed_at IS NULL
    UNION ALL
    SELECT n.is_dir
    FROM (SELECT DISTINCT node_id FROM my WHERE f.is_home) m
    JOIN nodes n ON n.id = m.node_id AND NOT owns($1, n.id, n.owner_id)
    WHERE share_bits($1, n.id, $2) > 0
) x ON TRUE
WHERE f.bits > 0
GROUP BY f.id
