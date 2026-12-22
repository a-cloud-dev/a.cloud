CREATE SCHEMA acloud_plugin_host;
REVOKE ALL ON SCHEMA acloud_plugin_host FROM PUBLIC;

CREATE TABLE plugin_sql_schemas (
    plugin_id text PRIMARY KEY,
    authority text NOT NULL,
    schema_name text NOT NULL UNIQUE,
    owner_role text NOT NULL UNIQUE,
    migrator_role text NOT NULL UNIQUE,
    created_at bigint NOT NULL
);

CREATE TABLE plugin_sql_logins (
    plugin_id text NOT NULL REFERENCES plugin_sql_schemas ON DELETE CASCADE,
    tenant text NOT NULL CHECK (length(tenant) BETWEEN 1 AND 160),
    role_name text NOT NULL UNIQUE,
    sealed_password text NOT NULL,
    created_at bigint NOT NULL,
    PRIMARY KEY (plugin_id, tenant)
);

CREATE TABLE plugin_sql_migrations (
    plugin_id text NOT NULL REFERENCES plugin_sql_schemas ON DELETE CASCADE,
    number bigint NOT NULL CHECK (number > 0),
    name text NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    statements text NOT NULL,
    checksum text NOT NULL,
    compatible_from bigint NOT NULL CHECK (compatible_from >= 0),
    applied_at bigint NOT NULL,
    PRIMARY KEY (plugin_id, number)
);

CREATE FUNCTION acloud_plugin_host.tenant() RETURNS text
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, pg_temp
    AS $$ SELECT tenant FROM public.plugin_sql_logins WHERE role_name = session_user $$;

CREATE FUNCTION acloud_plugin_host.record_migration(bigint, text, text, text, bigint, bigint)
    RETURNS void LANGUAGE sql VOLATILE SECURITY DEFINER SET search_path = pg_catalog, pg_temp
    AS $$
        INSERT INTO public.plugin_sql_migrations
            (plugin_id, number, name, statements, checksum, compatible_from, applied_at)
        SELECT plugin_id, $1, $2, $3, $4, $5, $6 FROM public.plugin_sql_schemas
        WHERE migrator_role = session_user
    $$;

REVOKE ALL ON FUNCTION acloud_plugin_host.tenant() FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.record_migration(bigint, text, text, text, bigint, bigint)
    FROM PUBLIC;

REVOKE ALL ON SCHEMA public FROM PUBLIC;

DO $$
DECLARE
    found regprocedure;
BEGIN
    EXECUTE format('REVOKE TEMPORARY ON DATABASE %I FROM PUBLIC', current_database());
    IF current_setting('is_superuser') = 'on' THEN
        FOR found IN
            SELECT p.oid::regprocedure FROM pg_proc p
            WHERE p.pronamespace = 'pg_catalog'::regnamespace
              AND (p.proname LIKE 'lo\_%'
                   OR p.proname LIKE 'pg\_advisory%'
                   OR p.proname LIKE 'pg\_try\_advisory%'
                   OR p.proname LIKE 'pg\_sleep%'
                   OR p.proname = 'pg_notify')
        LOOP
            EXECUTE format('REVOKE EXECUTE ON FUNCTION %s FROM PUBLIC', found);
        END LOOP;
    END IF;
END $$;

CREATE TABLE plugin_resources (
    number bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL CHECK (kind ~ '^[a-z0-9._-]{1,64}$'),
    resource_id text NOT NULL CHECK (length(resource_id) BETWEEN 1 AND 200),
    owner_id bigint REFERENCES users (id) ON DELETE SET NULL,
    shared boolean NOT NULL DEFAULT false,
    created_at bigint NOT NULL,
    PRIMARY KEY (tenant, plugin_id, kind, resource_id),
    CHECK (NOT shared OR owner_id IS NULL)
);

CREATE INDEX plugin_resources_owner ON plugin_resources (owner_id);

CREATE TABLE plugin_resource_shares (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL CHECK (kind ~ '^[a-z0-9._-]{1,64}$'),
    resource_id text NOT NULL CHECK (length(resource_id) BETWEEN 1 AND 200),
    user_id bigint REFERENCES users (id) ON DELETE CASCADE,
    group_id bigint REFERENCES groups (id) ON DELETE CASCADE,
    actions text[] NOT NULL CHECK (cardinality(actions) BETWEEN 1 AND 16),
    created_by bigint REFERENCES users (id) ON DELETE SET NULL,
    created_at bigint NOT NULL,
    CHECK ((user_id IS NULL) <> (group_id IS NULL)),
    FOREIGN KEY (tenant, plugin_id, kind, resource_id) REFERENCES plugin_resources
        ON DELETE CASCADE,
    UNIQUE NULLS NOT DISTINCT (tenant, plugin_id, kind, resource_id, user_id, group_id)
);

CREATE INDEX plugin_resource_shares_user ON plugin_resource_shares (user_id);
CREATE INDEX plugin_resource_shares_group ON plugin_resource_shares (group_id);

CREATE TABLE plugin_component_settings (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    plugin_id text NOT NULL,
    name text NOT NULL CHECK (name ~ '^[a-z0-9._-]{1,64}$'),
    value jsonb NOT NULL,
    updated_by bigint REFERENCES users (id) ON DELETE SET NULL,
    updated_at bigint NOT NULL,
    PRIMARY KEY (scope, plugin_id, name)
);

CREATE TABLE plugin_component_migrations (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    number bigint NOT NULL CHECK (number > 0),
    name text NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    statements text NOT NULL,
    PRIMARY KEY (plugin_id, digest, number),
    FOREIGN KEY (plugin_id, digest)
        REFERENCES plugin_component_artifacts (plugin_id, digest) ON DELETE CASCADE
);

CREATE TABLE plugin_work (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    scope text NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('published', 'event', 'job', 'search', 'source')),
    name text NOT NULL CHECK (name ~ '^[a-z0-9._-]{1,64}$'),
    job_key text CHECK (length(job_key) <= 200),
    payload jsonb NOT NULL,
    run_at bigint NOT NULL,
    attempts int NOT NULL DEFAULT 0,
    claimed_until bigint,
    failed_at bigint,
    error text CHECK (length(error) <= 2000),
    created_at bigint NOT NULL
);

CREATE UNIQUE INDEX plugin_work_waiting_key ON plugin_work (scope, tenant, plugin_id, kind, name, job_key)
    WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL;
CREATE INDEX plugin_work_due ON plugin_work (run_at) WHERE failed_at IS NULL;
CREATE INDEX plugin_work_plugin ON plugin_work (plugin_id);

CREATE TABLE plugin_component_subscriptions (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    consumer text NOT NULL,
    consumer_digest text NOT NULL,
    source text NOT NULL,
    name text NOT NULL,
    PRIMARY KEY (scope, consumer, consumer_digest, source, name),
    FOREIGN KEY (consumer, consumer_digest)
        REFERENCES plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE
);

CREATE TABLE plugin_job_schedules (
    scope text NOT NULL REFERENCES plugin_component_scopes ON DELETE CASCADE,
    plugin_id text NOT NULL,
    name text NOT NULL,
    schedule text NOT NULL,
    next_at bigint NOT NULL,
    PRIMARY KEY (scope, plugin_id, name)
);

ALTER TABLE suite_notifications DROP CONSTRAINT suite_notifications_app_check;
ALTER TABLE suite_notifications
    ADD CONSTRAINT suite_notifications_app_check CHECK (app ~ '^[a-z0-9-]{2,64}$'),
    ADD COLUMN plugin_tenant text,
    ADD COLUMN plugin_about jsonb,
    ADD COLUMN plugin_key text;

CREATE INDEX suite_notifications_of_plugins ON suite_notifications (app, plugin_tenant)
    WHERE plugin_tenant IS NOT NULL;

CREATE TABLE plugin_blobs (
    id text PRIMARY KEY,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    blob text NOT NULL CHECK (blob ~ '^[0-9a-f]{64}$'),
    name text NOT NULL,
    media_type text NOT NULL,
    size bigint NOT NULL,
    is_kept boolean NOT NULL DEFAULT false,
    created_at bigint NOT NULL
);
CREATE INDEX plugin_blobs_blob ON plugin_blobs (blob);
CREATE INDEX plugin_blobs_plugin ON plugin_blobs (plugin_id, tenant) WHERE is_kept;
CREATE TRIGGER plugin_blobs_dead_blob AFTER DELETE ON plugin_blobs
    FOR EACH ROW EXECUTE FUNCTION mark_dead_blob();

CREATE TABLE plugin_secrets (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    sealed text NOT NULL,
    host text NOT NULL,
    updated_at bigint NOT NULL,
    PRIMARY KEY (tenant, plugin_id, name)
);

CREATE TABLE plugin_search_entries (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    entry_id text NOT NULL,
    about jsonb NOT NULL,
    UNIQUE (tenant, plugin_id, entry_id)
);
CREATE INDEX plugin_search_entries_subject ON plugin_search_entries
    (tenant, plugin_id, (about -> 0 ->> 'kind'), (about -> 0 ->> 'id'));

CREATE FUNCTION public.plugin_notify(of_plugin text, of_tenant text, of_key text, notice jsonb)
    RETURNS void LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    people bigint[] := ARRAY(SELECT value::bigint
        FROM jsonb_array_elements_text(notice -> 'recipients'));
BEGIN
    DELETE FROM public.suite_notifications
    WHERE app = of_plugin AND plugin_tenant = of_tenant AND plugin_key = of_key
      AND user_id = ANY(people);
    INSERT INTO public.suite_notifications (user_id, app, kind, title, details, href,
        created_at, plugin_tenant, plugin_about, plugin_key)
    SELECT u.id, of_plugin, notice ->> 'kind', notice ->> 'title', notice -> 'details',
        notice ->> 'href', extract(epoch FROM clock_timestamp())::bigint, of_tenant,
        notice -> 'about', of_key
    FROM public.users u
    WHERE u.id = ANY(people) AND NOT EXISTS (
        SELECT 1 FROM public.notification_preferences p
        WHERE p.user_id = u.id AND p.app = of_plugin AND NOT p.enabled);
END $$;

REVOKE ALL ON FUNCTION public.plugin_notify(text, text, text, jsonb) FROM PUBLIC;

CREATE FUNCTION acloud_plugin_host.put(of_plugin text, of_tenant text, of_scope text, effects jsonb)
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
            UPDATE public.plugin_blobs SET is_kept = (effect ->> 'kind' = 'keep')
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
        ELSIF effect ->> 'kind' = 'live' THEN
            PERFORM pg_notify('acloud_plugin_live', jsonb_build_object('tenant', of_tenant,
                'plugin', of_plugin, 'subject', effect -> 'payload' -> 'subject')::text);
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

CREATE FUNCTION acloud_plugin_host.emit(of_scope text, effects jsonb)
    RETURNS void LANGUAGE sql VOLATILE SECURITY DEFINER SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT acloud_plugin_host.put(plugin_id, tenant, of_scope, effects)
        FROM public.plugin_sql_logins WHERE role_name = session_user
    $$;

REVOKE ALL ON FUNCTION acloud_plugin_host.put(text, text, text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.emit(text, jsonb) FROM PUBLIC;

CREATE FUNCTION public.plugin_work_announce_removal() RETURNS trigger
    LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    INSERT INTO public.plugin_work
        (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
    SELECT s.scope, s.scope, 'platform', 'published', TG_ARGV[0],
        jsonb_build_object('subject', jsonb_build_object('kind', TG_ARGV[1], 'id', OLD.id::text)),
        m.micros, m.micros
    FROM public.plugin_component_scopes s,
        (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
    WHERE s.active_generation > 0;
    RETURN OLD;
END $$;

CREATE TRIGGER users_removal_for_plugins AFTER DELETE ON users
    FOR EACH ROW WHEN (NOT OLD.is_team) EXECUTE FUNCTION public.plugin_work_announce_removal('person.removed', 'person');
CREATE TRIGGER groups_removal_for_plugins AFTER DELETE ON groups
    FOR EACH ROW EXECUTE FUNCTION public.plugin_work_announce_removal('group.removed', 'group');
