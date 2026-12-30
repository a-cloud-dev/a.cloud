CREATE TABLE public.plugin_kind_grants (
    tenant text NOT NULL,
    plugin_id text NOT NULL REFERENCES public.plugins (id) ON DELETE CASCADE,
    person_id bigint NOT NULL REFERENCES public.users (id) ON DELETE CASCADE,
    kinds text[] NOT NULL,
    with_shared boolean NOT NULL DEFAULT false,
    given_at bigint,
    refused_at bigint,
    look_at bigint NOT NULL DEFAULT 0,
    compare_at bigint NOT NULL DEFAULT 0,
    compared_everyone bigint NOT NULL DEFAULT 0,
    compared_own bigint NOT NULL DEFAULT 0,
    sweep_after bigint,
    counter bigint NOT NULL DEFAULT 0,
    nudged bigint NOT NULL DEFAULT 0,
    pruned bigint NOT NULL DEFAULT 0,
    epoch bigint NOT NULL DEFAULT (floor(random() * 1000000000000000)),
    failures integer NOT NULL DEFAULT 0,
    retry_at bigint NOT NULL DEFAULT 0,
    PRIMARY KEY (tenant, plugin_id, person_id),
    CHECK (num_nonnulls(given_at, refused_at) = 1)
);

CREATE INDEX plugin_kind_grants_person ON public.plugin_kind_grants (person_id);

CREATE INDEX plugin_kind_grants_plugin ON public.plugin_kind_grants (plugin_id);

CREATE TABLE public.plugin_kind_wanted (
    person_id bigint PRIMARY KEY,
    generation bigint NOT NULL,
    due_at bigint NOT NULL
);

CREATE TABLE public.plugin_kind_seen (
    tenant text NOT NULL,
    plugin_id text NOT NULL REFERENCES public.plugins (id) ON DELETE CASCADE,
    person_id bigint NOT NULL,
    node_id bigint NOT NULL,
    parent_id bigint,
    is_dir boolean NOT NULL,
    etag text NOT NULL,
    is_gone boolean NOT NULL DEFAULT false,
    is_dirty boolean NOT NULL DEFAULT false,
    is_shown boolean NOT NULL DEFAULT false,
    is_told boolean NOT NULL DEFAULT false,
    seq bigint,
    gone_at bigint,
    PRIMARY KEY (tenant, plugin_id, person_id, node_id),
    FOREIGN KEY (tenant, plugin_id, person_id)
        REFERENCES public.plugin_kind_grants (tenant, plugin_id, person_id) ON DELETE CASCADE
);

CREATE INDEX plugin_kind_seen_parent
    ON public.plugin_kind_seen (tenant, plugin_id, person_id, parent_id);

CREATE INDEX plugin_kind_seen_seq
    ON public.plugin_kind_seen (tenant, plugin_id, person_id, seq) WHERE (seq IS NOT NULL);

CREATE INDEX plugin_kind_seen_pending
    ON public.plugin_kind_seen (tenant, plugin_id, person_id, node_id)
    WHERE (is_dir AND etag = '');

CREATE INDEX plugin_kind_seen_dirty
    ON public.plugin_kind_seen (tenant, plugin_id, person_id, node_id)
    WHERE (is_dirty AND NOT is_dir);

CREATE FUNCTION public.compare_read_files_of(people bigint[]) RETURNS void
    LANGUAGE sql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
    SELECT pg_advisory_xact_lock(hashtextextended('plugin_kind_wanted', 0));
    INSERT INTO public.plugin_kind_wanted AS wanted (person_id, generation, due_at)
    SELECT person, 1, (extract(epoch FROM clock_timestamp()) * 1000000)::bigint + 60000000
    FROM unnest(coalesce(people, ARRAY[0]::bigint[])) AS person
    ORDER BY person
    ON CONFLICT (person_id) DO UPDATE SET
        generation = wanted.generation + 1,
        due_at = CASE
            WHEN wanted.due_at > excluded.due_at - 60000000 THEN wanted.due_at
            WHEN EXISTS (SELECT 1 FROM public.plugin_kind_grants k
                WHERE k.given_at IS NOT NULL AND CASE WHEN wanted.person_id = 0
                    THEN k.compared_everyone < wanted.generation
                    ELSE k.person_id = wanted.person_id
                        AND k.compared_own < wanted.generation END)
                THEN wanted.due_at
            ELSE excluded.due_at END;
$$;

CREATE FUNCTION public.rule_changes_what_apps_read() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE
    one public.iam_rules;
BEGIN
    FOR one IN
        SELECT * FROM (SELECT (OLD).* WHERE TG_OP <> 'INSERT'
            UNION ALL SELECT (NEW).* WHERE TG_OP <> 'DELETE') AS either
    LOOP
        CONTINUE WHEN NOT EXISTS (SELECT 1 FROM unnest(one.actions) a WHERE a LIKE 'files.%');
        PERFORM public.compare_read_files_of(CASE one.principal_kind
            WHEN 'user' THEN ARRAY[one.principal_id]
            WHEN 'group' THEN ARRAY(SELECT user_id FROM public.group_members
                WHERE group_id = one.principal_id)
        END);
    END LOOP;
    RETURN NULL;
END $$;

CREATE FUNCTION public.membership_changes_what_apps_read() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    PERFORM public.compare_read_files_of(
        ARRAY[CASE WHEN TG_OP = 'DELETE' THEN OLD.user_id ELSE NEW.user_id END]);
    RETURN NULL;
END $$;

CREATE TRIGGER rules_change_what_apps_read AFTER INSERT OR UPDATE OR DELETE ON public.iam_rules
    FOR EACH ROW EXECUTE FUNCTION public.rule_changes_what_apps_read();

CREATE TRIGGER members_change_what_apps_read AFTER INSERT OR DELETE ON public.group_members
    FOR EACH ROW EXECUTE FUNCTION public.membership_changes_what_apps_read();

CREATE FUNCTION public.end_readings_no_longer_permitted() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    UPDATE public.plugin_kind_grants k SET kinds = left_over.kinds, compare_at = 0
    FROM (
        SELECT g.tenant, g.person_id, ARRAY(
            SELECT kind FROM unnest(g.kinds) AS kind
            WHERE EXISTS (SELECT 1 FROM public.plugin_component_grants p
                    WHERE p.plugin_id = g.plugin_id AND p.capability = 'read-all'
                        AND p.resource = kind)
                AND EXISTS (SELECT 1 FROM public.plugin_component_grants p
                    WHERE p.plugin_id = g.plugin_id AND p.capability = 'acloud:platform/files')
        ) AS kinds
        FROM public.plugin_kind_grants g
        WHERE g.plugin_id = OLD.plugin_id AND g.given_at IS NOT NULL
    ) AS left_over
    WHERE k.plugin_id = OLD.plugin_id AND k.tenant = left_over.tenant
        AND k.person_id = left_over.person_id AND k.kinds <> left_over.kinds;
    RETURN NULL;
END $$;

CREATE CONSTRAINT TRIGGER permissions_end_what_apps_read
    AFTER DELETE ON public.plugin_component_grants
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    WHEN (old.capability IN ('read-all', 'acloud:platform/files'))
    EXECUTE FUNCTION public.end_readings_no_longer_permitted();

CREATE FUNCTION public.read_feeds_start_anew() RETURNS void
    LANGUAGE sql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
    UPDATE public.plugin_kind_grants
    SET epoch = floor(random() * 1000000000000000), compare_at = 0, look_at = 0;
$$;

CREATE INDEX nodes_owner_files ON public.nodes USING btree (owner_id, id)
    WHERE ((NOT is_dir) AND (trashed_at IS NULL) AND (mime > ''::text));

CREATE FUNCTION public.mime_of_kinds(mime text, kinds text[]) RETURNS boolean
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$ SELECT mime = ANY (kinds) OR split_part(mime, '/', 1) || '/*' = ANY (kinds) $$;

CREATE FUNCTION public.kinds_declared_by(app text) RETURNS text[]
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    SELECT coalesce(array_agg(DISTINCT kind.name), '{}')
    FROM public.plugin_component_live_members m
    CROSS JOIN LATERAL jsonb_array_elements(
        coalesce(m.manifest_json -> 'reads_all', '[]'::jsonb)) AS section(value)
    CROSS JOIN LATERAL jsonb_array_elements_text(section.value -> 'kinds') AS kind(name)
    WHERE m.plugin_id = app
$$;

CREATE FUNCTION public.kinds_permitted_to(app text) RETURNS text[]
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    SELECT coalesce(array_agg(kind.name), '{}')
    FROM unnest(public.kinds_declared_by(app)) AS kind(name)
    WHERE EXISTS (
        SELECT 1 FROM public.plugin_component_live_members m
        JOIN public.plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
        WHERE m.plugin_id = app AND g.capability = 'read-all' AND g.resource = kind.name)
    AND EXISTS (
        SELECT 1 FROM public.plugin_component_live_members m
        JOIN public.plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
        WHERE m.plugin_id = app AND g.capability = 'acloud:platform/files' AND g.resource = '')
$$;

ALTER TABLE public.plugin_work ADD COLUMN agent_key bigint;

DROP INDEX public.plugin_work_waiting_key;

CREATE UNIQUE INDEX plugin_work_waiting_key ON public.plugin_work
    (scope, tenant, plugin_id, kind, name, job_key,
        (CASE WHEN kind = 'job' THEN coalesce(agent_key, 0) ELSE 0 END))
    WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL;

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
                DO UPDATE SET payload = excluded.payload, run_at = excluded.run_at, attempts = 0,
                    agent_key = excluded.agent_key;
        END IF;
    END LOOP;
END $$;

CREATE OR REPLACE FUNCTION public.plugin_work_announce_groups(changed bigint[]) RETURNS void
    LANGUAGE sql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
    INSERT INTO public.plugin_work
        (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
    SELECT s.scope, s.scope, 'platform', 'published', 'group.changed', g.id::text,
        jsonb_build_object('subject', jsonb_build_object('kind', 'group', 'id', g.id::text)),
        m.micros, m.micros
    FROM public.plugin_component_scopes s,
        public.groups g,
        (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
    WHERE s.active_generation > 0 AND g.id = ANY(changed)
    ORDER BY s.scope, g.id
    ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key,
        (CASE WHEN kind = 'job' THEN coalesce(agent_key, 0) ELSE 0 END))
        WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
        DO UPDATE SET run_at = excluded.run_at
$$;
