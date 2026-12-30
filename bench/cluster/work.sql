SELECT count(*) FILTER (WHERE failed_at IS NULL AND run_at <= extract(epoch FROM now()) * 1000000), count(*) FILTER (WHERE failed_at IS NOT NULL) FROM plugin_work;
