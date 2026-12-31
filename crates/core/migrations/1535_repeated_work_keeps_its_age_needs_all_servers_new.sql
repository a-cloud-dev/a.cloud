CREATE OR REPLACE FUNCTION acloud_plugin_host.put(of_plugin text, of_tenant text, of_scope text, effects jsonb) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE
    effect jsonb;
    micros bigint := (extract(epoch FROM clock_timestamp()) * 1000000)::bigint;
BEGIN
    FOR effect IN SELECT value FROM jsonb_array_elements(effects) LOOP
        IF effect ->> 'kind' = 'cancel' THEN
            DELETE FROM public.plugin_work
            WHERE scope = of_scope AND tenant = of_tenant AND plugin_id = of_plugin
              AND kind = 'job' AND name = effect ->> 'name' AND job_key = effect ->> 'key'
              AND coalesce(agent_key, 0) = coalesce((effect ->> 'agent')::bigint, 0)
              AND claimed_until IS NULL;
        ELSIF effect ->> 'kind' = 'notify' THEN
            PERFORM public.plugin_notify(of_plugin, of_tenant, effect ->> 'key', effect -> 'payload');
        ELSIF effect ->> 'kind' = 'withdraw' THEN
            DELETE FROM public.suite_notifications
            WHERE app = of_plugin AND plugin_tenant = of_tenant
              AND plugin_about @> jsonb_build_array(effect -> 'payload' -> 'subject');
        ELSIF effect ->> 'kind' IN ('keep', 'release') THEN
            UPDATE public.plugin_blobs SET is_kept = (effect ->> 'kind' = 'keep'),
                is_used = is_used OR effect ->> 'kind' = 'release'
            WHERE id = effect ->> 'key' AND tenant = of_tenant AND plugin_id = of_plugin;
        ELSIF effect ->> 'kind' = 'secret-set' THEN
            PERFORM public.plugin_keep_secret(of_plugin, of_tenant, effect ->> 'key', effect -> 'payload');
        ELSIF effect ->> 'kind' = 'secret-remove' THEN
            PERFORM public.plugin_drop_secret(of_plugin, of_tenant, effect ->> 'key', effect -> 'payload');
            DELETE FROM public.plugin_keys
            WHERE tenant = of_tenant AND plugin_id = of_plugin AND name = effect ->> 'key';
            IF FOUND THEN
                INSERT INTO public.audit_events (at, actor_id, actor_name, action, outcome,
                    object_type, object_id, object_label, ip, user_agent, details)
                VALUES (micros / 1000000, NULL, '', 'component.key_delete', 'ok', 'component',
                    of_plugin, of_plugin, '', '',
                    jsonb_build_object('name', effect ->> 'key', 'tenant', of_tenant));
            END IF;
        ELSIF effect ->> 'kind' = 'live' THEN
            PERFORM pg_notify('acloud_plugin_live', jsonb_build_object('tenant', of_tenant,
                'plugin', of_plugin, 'subject', effect -> 'payload' -> 'subject')::text);
        ELSIF effect ->> 'kind' = 'tell' THEN
            PERFORM pg_notify('acloud_plugin_news', jsonb_build_object('tenant', of_tenant,
                'plugin', of_plugin, 'name', effect -> 'payload' -> 'name',
                'text', effect -> 'payload' -> 'text')::text);
        ELSE
            INSERT INTO public.plugin_work
                (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at, agent_key)
            VALUES (of_scope, of_tenant, of_plugin, effect ->> 'kind', effect ->> 'name',
                effect ->> 'key', effect -> 'payload',
                coalesce((effect ->> 'run_at')::bigint, micros), micros,
                (effect ->> 'agent')::bigint)
            ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key,
                (CASE WHEN kind = 'job' THEN coalesce(agent_key, 0) ELSE 0 END))
                WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
                DO UPDATE SET payload = excluded.payload, attempts = 0,
                    run_at = CASE WHEN excluded.run_at <= excluded.created_at
                        THEN least(plugin_work.run_at, excluded.run_at) ELSE excluded.run_at END,
                    agent_key = excluded.agent_key;
        END IF;
    END LOOP;
END $$;
