WITH RECURSIVE gone (node_id, is_dir) AS (
    SELECT node_id, is_dir FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)
        AND parent_id IS NULL AND node_id <> ALL ($4)
    UNION
    SELECT s.node_id, s.is_dir FROM gone g
    JOIN plugin_kind_seen s
        ON (s.tenant, s.plugin_id, s.person_id, s.parent_id) = ($1, $2, $3, g.node_id)
    WHERE s.node_id <> ALL ($4)
),
kept AS (
    UPDATE plugin_kind_seen s SET parent_id = NULL FROM gone g
    WHERE (s.tenant, s.plugin_id, s.person_id, s.parent_id) = ($1, $2, $3, g.node_id)
        AND s.node_id = ANY ($4)
),
dropped AS (
    DELETE FROM plugin_kind_seen s USING gone g
    WHERE (s.tenant, s.plugin_id, s.person_id, s.node_id) = ($1, $2, $3, g.node_id) AND g.is_dir
)
UPDATE plugin_kind_seen s SET is_gone = true, is_dirty = true FROM gone g
WHERE (s.tenant, s.plugin_id, s.person_id, s.node_id) = ($1, $2, $3, g.node_id)
    AND NOT g.is_dir AND NOT s.is_gone
