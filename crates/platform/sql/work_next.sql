SELECT (
    SELECT min(at) FROM (
        SELECT min(run_at) AS at FROM plugin_work
        WHERE scope = $1 AND failed_at IS NULL AND claimed_until IS NULL
          AND (run_at > $2 OR kind IN ('published', 'search'))
        UNION ALL
        SELECT min(claimed_until) FROM plugin_work
        WHERE scope = $1 AND failed_at IS NULL AND claimed_until > $2
        UNION ALL
        SELECT min(next_at) FROM plugin_job_schedules WHERE scope = $1 AND next_at > $2
    ) AS waiting
) AS at,
EXISTS ({{listening}}) OR EXISTS (SELECT 1 FROM plugin_file_seen WHERE scope = $1)
    OR EXISTS (SELECT 1 FROM plugin_kind_grants WHERE given_at IS NOT NULL) AS is_watching
