SELECT m.plugin_id, job ->> 'name',
    CASE WHEN job ->> 'every' IS NOT NULL THEN 'every ' || (job ->> 'every')
         ELSE 'daily ' || (job ->> 'daily') END
FROM plugin_component_scopes s
JOIN plugin_component_live_members m ON m.scope = s.scope AND m.generation = s.active_generation
CROSS JOIN LATERAL jsonb_array_elements(coalesce(m.manifest_json -> 'jobs', '[]')) AS job
WHERE s.scope = $1 AND (job ->> 'every' IS NOT NULL OR job ->> 'daily' IS NOT NULL)
ORDER BY 1, 2
