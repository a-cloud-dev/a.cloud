WITH RECURSIVE
{{my_shares}},
top AS MATERIALIZED (
    SELECT n.id, n.is_dir
    FROM (SELECT DISTINCT node_id FROM my WHERE $3::bigint IS NULL) m
    JOIN nodes n ON n.id = m.node_id AND n.owner_id <> $1
    WHERE share_bits($1, n.id, $2) > 0
    UNION ALL
    SELECT n.id, n.is_dir
    FROM nodes n
    WHERE n.id = $3::bigint AND {{held}} > 0
),
folders AS (
    SELECT id FROM top WHERE is_dir
    UNION
    SELECT d.id
    FROM folders f
    JOIN nodes d ON d.parent_id = f.id AND d.is_dir AND d.trashed_at IS NULL
),
found AS (
    (
        SELECT n.id, n.mtime
        FROM nodes n
        WHERE $3::bigint IS NULL AND n.owner_id = $1 AND NOT {{waits}} AND {{in_time}}
          AND node_is_reachable(n.id)
        ORDER BY n.mtime DESC, n.id
        LIMIT $9
    )
    UNION
    (
        SELECT n.id, n.mtime
        FROM folders f
        JOIN nodes n ON n.parent_id = f.id
        WHERE {{in_time}}
        ORDER BY n.mtime DESC, n.id
        LIMIT $9
    )
    UNION
    (
        SELECT n.id, n.mtime
        FROM top t
        JOIN nodes n ON n.id = t.id
        WHERE {{in_time}}
        ORDER BY n.mtime DESC, n.id
        LIMIT $9
    )
    ORDER BY mtime DESC, id
    LIMIT $9
)
SELECT
    {{entry_one}},
    {{held}} AS permissions,
    {{is_mount}} AS is_mount
FROM found
JOIN nodes n ON n.id = found.id
JOIN users o ON o.id = n.owner_id
ORDER BY n.mtime DESC, n.id
