WITH declared AS (
    SELECT m.plugin_id, job ->> 'name' AS name,
        CASE WHEN job ->> 'every' IS NOT NULL THEN 'every ' || (job ->> 'every')
             ELSE 'daily ' || (job ->> 'daily') END AS schedule
    FROM plugin_component_scopes s
    JOIN plugin_component_live_members m ON m.scope = s.scope AND m.generation = s.active_generation
    CROSS JOIN LATERAL jsonb_array_elements(coalesce(m.manifest_json -> 'jobs', '[]')) AS job
    WHERE s.scope = $1 AND (job ->> 'every' IS NOT NULL OR job ->> 'daily' IS NOT NULL)
),
known AS (
    SELECT plugin_id, name, schedule, next_at FROM plugin_job_schedules WHERE scope = $1
)
SELECT plugin_id, name, d.schedule
FROM declared d
FULL JOIN known k USING (plugin_id, name)
WHERE d.schedule IS DISTINCT FROM k.schedule OR k.next_at <= $2
ORDER BY 1, 2
