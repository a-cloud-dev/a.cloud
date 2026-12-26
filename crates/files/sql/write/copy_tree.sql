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
    SELECT m.new_id, p.namespace, p.name, p.value
    FROM node_properties p
    JOIN map m ON m.old_id = p.node_id
    WHERE p.user_id = $7
),
bytes AS (
    SELECT
        (SELECT sum(32 + octet_length(namespace) + octet_length(name) + octet_length(value)) FROM carried)
        + (SELECT sum(32 + octet_length(namespace) + octet_length(name) + octet_length(value))
           FROM node_properties WHERE user_id = $7) AS after_copy
),
copied_properties AS (
    INSERT INTO node_properties (user_id, node_id, namespace, name, value)
    SELECT $7, c.new_id, c.namespace, c.name, c.value
    FROM carried c, bytes b
    WHERE b.after_copy <= $8::bigint
)
SELECT new_id FROM map WHERE old_id = $1
