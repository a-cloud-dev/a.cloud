CREATE TABLE public.app_managers (
    id text NOT NULL PRIMARY KEY CHECK (id ~ '^[a-z0-9]([a-z0-9-]{0,46}[a-z0-9])?$'),
    made_by bigint REFERENCES public.users (id) ON DELETE SET NULL,
    made_at bigint NOT NULL
);

CREATE TABLE public.app_manager_keys (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 64 AND name !~ '[[:cntrl:]]'),
    key_hash bytea NOT NULL UNIQUE CHECK (octet_length(key_hash) = 32),
    abilities text[] NOT NULL CHECK (cardinality(abilities) > 0 AND abilities <@
        ARRAY['apps:read', 'apps:write', 'apps:approve', 'sources:write', 'pools:write']),
    networks cidr[] NOT NULL DEFAULT '{}',
    apps text[] CHECK (cardinality(apps) > 0),
    takes_over boolean NOT NULL DEFAULT false,
    made_by bigint REFERENCES public.users (id) ON DELETE SET NULL,
    made_at bigint NOT NULL,
    expires_at bigint NOT NULL,
    last_used_at bigint,
    last_used_from text,
    ended_at bigint,
    ended_why text CHECK (ended_why IN ('revoked', 'maker', 'restore')),
    CHECK (expires_at > made_at AND expires_at <= made_at + 365 * 86400),
    CHECK (apps IS NULL OR NOT abilities && ARRAY['sources:write', 'pools:write']),
    CHECK ((ended_at IS NULL) = (ended_why IS NULL))
);

CREATE INDEX app_manager_keys_of_manager ON public.app_manager_keys (manager_id, id);
CREATE INDEX app_manager_keys_of_maker ON public.app_manager_keys (made_by) WHERE ended_at IS NULL;

CREATE FUNCTION public.end_app_manager_keys() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    UPDATE public.app_manager_keys
    SET ended_at = extract(epoch FROM clock_timestamp())::bigint, ended_why = 'maker'
    WHERE made_by = OLD.id AND ended_at IS NULL;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END $$;

REVOKE ALL ON FUNCTION public.end_app_manager_keys() FROM PUBLIC;

CREATE TRIGGER an_administrator_no_more_ends_manager_keys BEFORE UPDATE OF is_admin, is_disabled ON public.users
    FOR EACH ROW WHEN ((OLD.is_admin AND NOT NEW.is_admin) OR (NEW.is_disabled AND NOT OLD.is_disabled))
    EXECUTE FUNCTION public.end_app_manager_keys();

CREATE TRIGGER a_removed_person_ends_manager_keys BEFORE DELETE ON public.users
    FOR EACH ROW EXECUTE FUNCTION public.end_app_manager_keys();
