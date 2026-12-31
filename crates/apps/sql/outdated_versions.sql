WITH live AS (
    SELECT DISTINCT m.plugin_id, m.digest
    FROM plugin_component_members m
    JOIN plugin_component_scopes s
        ON s.scope = m.scope AND s.active_generation = m.generation
),
last_live AS (
    SELECT DISTINCT ON (v.plugin_id) v.plugin_id, v.digest
    FROM plugin_component_versions v
    WHERE v.was_live AND NOT EXISTS (SELECT 1 FROM live l WHERE l.plugin_id = v.plugin_id)
    ORDER BY v.plugin_id, v.used_at DESC
),
recent AS (
    SELECT plugin_id, digest, used_at,
        rank() OVER (PARTITION BY plugin_id ORDER BY used_at DESC) AS place
    FROM plugin_component_versions
    WHERE was_live
),
used AS (
    SELECT plugin_id, digest FROM live
    UNION SELECT plugin_id, digest FROM last_live
    UNION SELECT plugin_id, digest FROM recent WHERE used_at > $1 AND place <= $2 + 1
),
kept AS (
    SELECT plugin_id, digest FROM used
    UNION
    SELECT u.plugin_id, v.came_after
    FROM used u JOIN plugin_component_versions v USING (plugin_id, digest)
)
SELECT a.plugin_id, a.digest, a.version
FROM plugin_component_artifacts a
JOIN plugin_component_versions v USING (plugin_id, digest)
WHERE v.was_live AND NOT EXISTS (
    SELECT 1 FROM kept k WHERE (k.plugin_id, k.digest) = (a.plugin_id, a.digest))
ORDER BY a.plugin_id, a.version
