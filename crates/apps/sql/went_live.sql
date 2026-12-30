WITH RECURSIVE after AS (
    SELECT plugin_id, digest FROM plugin_component_members WHERE scope = $1 AND generation = $3
),
before AS (
    SELECT plugin_id, digest FROM plugin_component_members WHERE scope = $1 AND generation = $2
),
replaced AS (
    SELECT a.plugin_id, coalesce(b.digest,
        (SELECT v.digest FROM plugin_component_versions v
         WHERE v.plugin_id = a.plugin_id AND v.was_live
         ORDER BY v.used_at DESC LIMIT 1)) AS digest
    FROM after a LEFT JOIN before b USING (plugin_id)
),
older AS (
    SELECT plugin_id, digest FROM replaced
    UNION
    SELECT o.plugin_id, v.came_after
    FROM older o JOIN plugin_component_versions v USING (plugin_id, digest)
    WHERE v.came_after IS NOT NULL
),
gone AS (
    UPDATE plugin_component_versions v SET used_at = $4
    FROM before b
    WHERE (v.plugin_id, v.digest) = (b.plugin_id, b.digest)
      AND NOT EXISTS (SELECT 1 FROM after a WHERE (a.plugin_id, a.digest) = (b.plugin_id, b.digest))
)
UPDATE plugin_component_versions v
SET used_at = $4 + 1, was_live = true,
    came_after = CASE WHEN EXISTS (
            SELECT 1 FROM older o
            WHERE v.was_live AND (o.plugin_id, o.digest) = (v.plugin_id, v.digest))
        THEN v.came_after ELSE r.digest END
FROM after a JOIN replaced r USING (plugin_id)
WHERE (v.plugin_id, v.digest) = (a.plugin_id, a.digest)
