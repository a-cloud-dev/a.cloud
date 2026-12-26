WITH RECURSIVE sub AS (
    SELECT id FROM nodes WHERE id = $1
    UNION ALL
    SELECT n.id
    FROM nodes n
    JOIN sub ON n.parent_id = sub.id
    WHERE n.trashed_at IS NULL
),
orphaned AS (
    UPDATE nodes
    SET parent_id = (SELECT r.id FROM nodes r WHERE r.owner_id = $3 AND r.parent_id IS NULL)
    WHERE parent_id IN (SELECT id FROM sub) AND trashed_at IS NOT NULL
    RETURNING id
),
unshared AS (
    DELETE FROM shares
    WHERE node_id IN (SELECT id FROM sub)
    RETURNING id
),
moved_versions AS (
    UPDATE versions
    SET owner_id = $2
    WHERE node_id IN (SELECT id FROM sub)
    RETURNING size
),
owned AS (
    UPDATE nodes
    SET owner_id = $2
    FROM sub
    WHERE nodes.id = sub.id
    RETURNING nodes.id
)
SELECT
    (SELECT count(*) FROM owned)::bigint,
    (SELECT COALESCE(sum(size), 0) FROM moved_versions)::bigint,
    (SELECT count(*) FROM orphaned)::bigint + (SELECT count(*) FROM unshared)::bigint
