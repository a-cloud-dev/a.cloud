SELECT format(wanted, $1::text)
FROM (
    SELECT format(statement, n.nspname) AS wanted
    FROM pg_namespace n,
        unnest(ARRAY[
            'GRANT USAGE ON SCHEMA %1$I TO %%1$I',
            'GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA %1$I TO %%1$I',
            'GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA %1$I TO %%1$I',
            'GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA %1$I TO %%1$I'
        ]) AS statement
    WHERE n.nspname IN ('public', 'laravel')
    UNION ALL
    SELECT 'GRANT USAGE ON SCHEMA acloud_plugin_host TO %1$I'
    UNION ALL
    SELECT 'GRANT EXECUTE ON FUNCTION acloud_plugin_host.put(text, text, text, jsonb) TO %1$I'
    UNION ALL
    SELECT 'GRANT EXECUTE ON FUNCTION acloud_plugin_host.resource_state(text, text, text, text) TO %1$I'
    UNION ALL
    SELECT 'GRANT EXECUTE ON FUNCTION acloud_plugin_host.write_rights(text, text, jsonb) TO %1$I'
    UNION ALL
    SELECT format('GRANT EXECUTE ON FUNCTION acloud_plugin_host.%s TO %%1$I', f)
    FROM unnest(ARRAY[
        'rules_now(bigint)',
        'require_as_before(text, text, jsonb)',
        'require_receivers(jsonb, jsonb, boolean)',
        'require_manager(text, text, text, text)',
        'forget_entries_of_let_go(text, text, jsonb)'
    ]) AS f
    UNION ALL
    SELECT format('GRANT EXECUTE ON FUNCTION %s TO %%1$I', p.oid::regprocedure)
    FROM pg_proc p
    WHERE current_setting('is_superuser') = 'on'
      AND p.pronamespace = 'pg_catalog'::regnamespace
      AND (p.proname LIKE 'pg\_advisory%'
           OR p.proname LIKE 'pg\_try\_advisory%'
           OR p.proname = 'pg_notify')
) AS grants
