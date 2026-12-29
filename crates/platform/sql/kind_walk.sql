WITH RECURSIVE listed AS (
    SELECT c.id, c.parent_id, c.is_dir, c.etag FROM nodes c
    WHERE c.parent_id = ANY ($4) AND c.trashed_at IS NULL
        AND (c.is_dir OR mime_of_kinds(c.mime, $5))
),
files AS (
    INSERT INTO plugin_kind_seen AS seen
        (tenant, plugin_id, person_id, node_id, parent_id, is_dir, etag, seq)
    SELECT $1, $2, $3, id, parent_id, false, etag, nextval('plugin_kind_seq')
    FROM listed WHERE NOT is_dir
    ON CONFLICT (tenant, plugin_id, person_id, node_id) DO UPDATE SET
        parent_id = excluded.parent_id, etag = excluded.etag, is_gone = false,
        seq = CASE WHEN seen.etag <> excluded.etag OR seen.is_gone THEN excluded.seq
            ELSE seen.seq END
),
folders AS (
    INSERT INTO plugin_kind_seen AS seen
        (tenant, plugin_id, person_id, node_id, parent_id, is_dir, etag)
    SELECT $1, $2, $3, id, parent_id, true, '' FROM listed WHERE is_dir
    ON CONFLICT (tenant, plugin_id, person_id, node_id) DO UPDATE SET
        parent_id = excluded.parent_id,
        etag = CASE
            WHEN seen.etag = (SELECT l.etag FROM listed l WHERE l.id = seen.node_id)
            THEN seen.etag ELSE '' END
),
gone (node_id, is_dir) AS (
    SELECT s.node_id, s.is_dir FROM plugin_kind_seen s
    WHERE (s.tenant, s.plugin_id, s.person_id) = ($1, $2, $3) AND s.parent_id = ANY ($4)
        AND NOT EXISTS (SELECT 1 FROM listed l WHERE l.id = s.node_id)
        AND NOT EXISTS (SELECT 1 FROM nodes n
            JOIN plugin_kind_seen p
                ON (p.tenant, p.plugin_id, p.person_id, p.node_id) = ($1, $2, $3, n.parent_id)
            WHERE n.id = s.node_id AND n.trashed_at IS NULL
                AND (n.is_dir OR mime_of_kinds(n.mime, $5))
                AND n.parent_id <> ALL ($4))
    UNION
    SELECT s.node_id, s.is_dir FROM gone g
    JOIN plugin_kind_seen s
        ON (s.tenant, s.plugin_id, s.person_id, s.parent_id) = ($1, $2, $3, g.node_id)
),
dropped AS (
    DELETE FROM plugin_kind_seen s USING gone g
    WHERE (s.tenant, s.plugin_id, s.person_id, s.node_id) = ($1, $2, $3, g.node_id) AND g.is_dir
)
UPDATE plugin_kind_seen s SET is_gone = true, seq = nextval('plugin_kind_seq') FROM gone g
WHERE (s.tenant, s.plugin_id, s.person_id, s.node_id) = ($1, $2, $3, g.node_id)
    AND NOT g.is_dir AND NOT s.is_gone
