CREATE TABLE plugin_keys (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    sealed text NOT NULL,
    public text NOT NULL,
    created_at bigint NOT NULL,
    PRIMARY KEY (tenant, plugin_id, name)
);

CREATE TABLE plugin_data_owners (
    plugin_id text PRIMARY KEY,
    authority text NOT NULL,
    name text NOT NULL,
    removed_at bigint
);

INSERT INTO plugin_data_owners (plugin_id, authority, name)
SELECT p.plugin_id, p.authority, coalesce(i.manifest_json ->> 'name', p.plugin_id)
FROM plugin_component_publishers p
JOIN plugins i ON i.id = p.plugin_id;

CREATE OR REPLACE FUNCTION acloud_plugin_host.put(of_plugin text, of_tenant text, of_scope text, effects jsonb)
    RETURNS void LANGUAGE plpgsql VOLATILE SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    effect jsonb;
    micros bigint := (extract(epoch FROM clock_timestamp()) * 1000000)::bigint;
BEGIN
    FOR effect IN SELECT value FROM jsonb_array_elements(effects) LOOP
        IF effect ->> 'kind' = 'cancel' THEN
            DELETE FROM public.plugin_work
            WHERE scope = of_scope AND tenant = of_tenant AND plugin_id = of_plugin
              AND kind = 'job' AND name = effect ->> 'name' AND job_key = effect ->> 'key'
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
            INSERT INTO public.plugin_secrets (tenant, plugin_id, name, sealed, host, updated_at)
            VALUES (of_tenant, of_plugin, effect ->> 'key', effect -> 'payload' ->> 'sealed',
                effect -> 'payload' ->> 'host', micros)
            ON CONFLICT (tenant, plugin_id, name) DO UPDATE SET sealed = excluded.sealed,
                host = excluded.host, updated_at = excluded.updated_at;
        ELSIF effect ->> 'kind' = 'secret-remove' THEN
            DELETE FROM public.plugin_secrets
            WHERE tenant = of_tenant AND plugin_id = of_plugin AND name = effect ->> 'key';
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
                (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
            VALUES (of_scope, of_tenant, of_plugin, effect ->> 'kind', effect ->> 'name',
                effect ->> 'key', effect -> 'payload',
                coalesce((effect ->> 'run_at')::bigint, micros), micros)
            ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key)
                WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
                DO UPDATE SET payload = excluded.payload, run_at = excluded.run_at, attempts = 0;
        END IF;
    END LOOP;
END $$;
