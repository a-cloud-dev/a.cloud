ALTER TABLE plugin_secrets
    ADD COLUMN person_id bigint REFERENCES users(id) ON DELETE CASCADE;

CREATE INDEX plugin_secrets_of_person ON plugin_secrets (person_id, tenant, plugin_id);

CREATE FUNCTION public.plugin_tell_of_secret(of_plugin text, of_tenant text, of_name text, what text, actor bigint) RETURNS void
    LANGUAGE sql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
        INSERT INTO public.audit_events (at, actor_id, actor_name, action, outcome,
            object_type, object_id, object_label, ip, user_agent, details)
        VALUES (extract(epoch FROM clock_timestamp())::bigint, actor,
            CASE WHEN actor IS NULL THEN of_plugin
                ELSE coalesce((SELECT username FROM public.users WHERE id = actor), '') END,
            'component.secret_of_person.' || what, 'ok', 'component', of_plugin, of_plugin, '', '',
            jsonb_build_object('name', of_name, 'scope', of_tenant));
    $$;

CREATE FUNCTION public.plugin_keep_secret(of_plugin text, of_tenant text, of_name text, kept jsonb) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE
    person bigint := (kept ->> 'person')::bigint;
    is_replaced boolean;
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended('secrets ' || of_tenant || ' ' || of_plugin, 0));
    is_replaced := EXISTS (SELECT 1 FROM public.plugin_secrets
        WHERE tenant = of_tenant AND plugin_id = of_plugin AND name = of_name);
    INSERT INTO public.plugin_secrets AS found (tenant, plugin_id, name, sealed, host, person_id, updated_at)
    VALUES (of_tenant, of_plugin, of_name, kept ->> 'sealed', kept ->> 'host', person,
        (extract(epoch FROM clock_timestamp()) * 1000000)::bigint)
    ON CONFLICT (tenant, plugin_id, name) DO UPDATE SET sealed = excluded.sealed,
        host = excluded.host, updated_at = excluded.updated_at
        WHERE found.person_id IS NOT DISTINCT FROM excluded.person_id;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'this secret belongs to somebody else' USING ERRCODE = 'unique_violation';
    END IF;
    IF NOT is_replaced AND (SELECT count(*) FROM public.plugin_secrets
        WHERE tenant = of_tenant AND plugin_id = of_plugin
          AND person_id IS NOT DISTINCT FROM person) > (kept ->> 'most')::bigint THEN
        RAISE EXCEPTION 'too many secrets' USING ERRCODE = 'program_limit_exceeded';
    END IF;
    IF person IS NOT NULL THEN
        PERFORM public.plugin_tell_of_secret(of_plugin, of_tenant, of_name,
            CASE WHEN is_replaced THEN 'replace' ELSE 'set' END, person);
    END IF;
END $$;

CREATE FUNCTION public.plugin_drop_secret(of_plugin text, of_tenant text, of_name text, dropped jsonb) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE
    remover bigint := (dropped ->> 'by')::bigint;
    person bigint;
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended('secrets ' || of_tenant || ' ' || of_plugin, 0));
    DELETE FROM public.plugin_secrets
    WHERE tenant = of_tenant AND plugin_id = of_plugin AND name = of_name
    RETURNING person_id INTO person;
    IF person IS NULL THEN
        RETURN;
    END IF;
    IF person <> remover THEN
        RAISE EXCEPTION 'this secret belongs to somebody else' USING ERRCODE = 'unique_violation';
    END IF;
    PERFORM public.plugin_tell_of_secret(of_plugin, of_tenant, of_name, 'remove', remover);
END $$;

CREATE FUNCTION public.plugin_forget_connection_secrets() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    DELETE FROM public.plugin_secrets
    WHERE plugin_id = OLD.id AND (person_id IS NOT NULL OR strpos(host, '@') > 0);
    RETURN NULL;
END $$;

CREATE TRIGGER a_removed_app_leaves_no_connection_secrets AFTER DELETE ON public.plugins
    FOR EACH ROW EXECUTE FUNCTION public.plugin_forget_connection_secrets();

REVOKE ALL ON FUNCTION public.plugin_forget_connection_secrets() FROM PUBLIC;
REVOKE ALL ON FUNCTION public.plugin_tell_of_secret(text, text, text, text, bigint) FROM PUBLIC;
REVOKE ALL ON FUNCTION public.plugin_keep_secret(text, text, text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION public.plugin_drop_secret(text, text, text, jsonb) FROM PUBLIC;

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
