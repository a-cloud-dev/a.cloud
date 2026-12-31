SELECT (
    SELECT min(at) FROM (
        SELECT min(run_at) AS at FROM plugin_work
        WHERE scope = $1 AND failed_at IS NULL AND claimed_until IS NULL
          AND (kind IN ('published', 'search') OR
              run_at > $2 AND (plugin_id = ANY ($4::text[])) <> $3)
        UNION ALL
        SELECT min(run_at + $6) FROM plugin_work
        WHERE scope = $1 AND failed_at IS NULL AND claimed_until IS NULL
          AND plugin_id = ANY ($5::text[]) AND run_at + $6 > $2
        UNION ALL
        SELECT min(claimed_until) FROM plugin_work
        WHERE scope = $1 AND failed_at IS NULL AND claimed_until > $2
          AND ((plugin_id = ANY ($4::text[])) <> $3 OR plugin_id = ANY ($5::text[]))
        UNION ALL
        SELECT min(next_at) FROM plugin_job_schedules WHERE scope = $1 AND next_at > $2
    ) AS waiting
) AS at,
EXISTS ({{listening}}) OR EXISTS (SELECT 1 FROM plugin_file_seen WHERE scope = $1) AS is_watching
