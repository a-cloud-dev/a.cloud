SELECT set_config('log_statement', 'none', true),
    set_config('log_min_error_statement', 'panic', true)
WHERE current_setting('is_superuser') = 'on'
