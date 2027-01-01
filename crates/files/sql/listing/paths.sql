WITH RECURSIVE up AS (
    SELECT n.id AS node_id, n.id, n.parent_id, n.owner_id, n.name, n.is_dir, 0 AS depth,
        n.trashed_at IS NOT NULL AS is_trashed
    FROM nodes n
    WHERE n.id = ANY($3) AND ($4 OR {{held}} > 0)
    UNION ALL
    SELECT up.node_id, p.id, p.parent_id, p.owner_id, p.name, p.is_dir, up.depth + 1,
        p.trashed_at IS NOT NULL
    FROM up
    JOIN nodes p ON p.id = up.parent_id
)
SELECT
    up.node_id,
    up.id,
    up.name,
    up.is_dir,
    up.is_trashed,
    EXISTS (
        SELECT 1 FROM shares s WHERE s.node_id = up.id AND {{applicable}}
    ) AND NOT owns($1, up.id, up.owner_id) AS is_top,
    EXISTS (
        SELECT 1 FROM team_folders tf WHERE tf.node_id = up.id AND tf.deleted_at IS NULL
    ) AS is_team,
    (SELECT r.id FROM nodes r WHERE r.owner_id = $1 AND r.parent_id IS NULL) AS home
FROM up
ORDER BY up.node_id, up.depth
