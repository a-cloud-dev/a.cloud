WITH parent AS MATERIALIZED (
    SELECT n.id, n.name, n.is_dir, n.size, n.mime, n.mtime, n.owner_id, n.parent_id,
           {{held}} AS bits
    FROM nodes n
    WHERE n.id = $3
)
SELECT p.id, p.name, p.is_dir, p.size, p.mime, p.mtime, p.owner_id,
       p.parent_id IS NULL AND p.owner_id = $1 AS is_home
FROM parent p
WHERE p.bits > 0

UNION ALL

SELECT c.id, c.name, c.is_dir, c.size, c.mime, c.mtime, c.owner_id, NULL
FROM parent p
JOIN nodes c ON c.parent_id = p.id AND c.trashed_at IS NULL
WHERE p.bits > 0
