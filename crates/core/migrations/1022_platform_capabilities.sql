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
