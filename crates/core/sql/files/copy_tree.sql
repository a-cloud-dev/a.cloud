WITH RECURSIVE sub AS (
    SELECT id, parent_id, name, is_dir, size, mime, blob, mtime, checksum, modified_by
    FROM nodes
    WHERE id = $1
    UNION ALL
    SELECT n.id, n.parent_id, n.name, n.is_dir, n.size, n.mime, n.blob, n.mtime, n.checksum, n.modified_by
    FROM nodes n
    JOIN sub ON n.parent_id = sub.id
    WHERE n.trashed_at IS NULL
),
map AS MATERIALIZED (
    SELECT id AS old_id, nextval(pg_get_serial_sequence('nodes', 'id')) AS new_id
    FROM sub
),
copied AS (
    INSERT INTO nodes (id, owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at, checksum, modified_by)
    OVERRIDING SYSTEM VALUE
    SELECT
        m.new_id,
        $2,
        CASE WHEN s.id = $1 THEN $3 ELSE pm.new_id END,
        CASE WHEN s.id = $1 THEN $4 ELSE s.name END,
        s.is_dir,
        s.size,
        CASE WHEN s.id = $1 AND NOT s.is_dir THEN $5 ELSE s.mime END,
        s.blob,
        fresh_etag(),
        s.mtime,
        $6,
        s.checksum,
        CASE WHEN s.id = $1 THEN $7 ELSE s.modified_by END
    FROM sub s
    JOIN map m ON m.old_id = s.id
    LEFT JOIN map pm ON pm.old_id = s.parent_id
    RETURNING id
),
carried AS (
    SELECT p.user_id, sum(32 + octet_length(p.namespace) + octet_length(p.name) + octet_length(p.value)) AS bytes
    FROM node_properties p
    JOIN map m ON m.old_id = p.node_id
    GROUP BY p.user_id
),
with_room AS (
    SELECT c.user_id
    FROM carried c
    JOIN node_properties held ON held.user_id = c.user_id
    GROUP BY c.user_id, c.bytes
    HAVING c.bytes + sum(32 + octet_length(held.namespace) + octet_length(held.name) + octet_length(held.value)) <= $8::bigint
),
copied_properties AS (
    INSERT INTO node_properties (user_id, node_id, namespace, name, value)
    SELECT p.user_id, m.new_id, p.namespace, p.name, p.value
    FROM node_properties p
    JOIN map m ON m.old_id = p.node_id
    JOIN with_room r ON r.user_id = p.user_id
)
SELECT new_id FROM map WHERE old_id = $1
