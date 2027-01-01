CREATE TABLE public.accounts_leaving (
    account bigint PRIMARY KEY REFERENCES public.users (id) ON DELETE CASCADE,
    begun_at bigint NOT NULL,
    begun_by bigint,
    begun_by_name text NOT NULL,
    to_user bigint,
    to_team bigint,
    entries bigint NOT NULL,
    failures integer NOT NULL DEFAULT 0,
    due_at bigint NOT NULL DEFAULT 0,
    CHECK (num_nonnulls(to_user, to_team) <= 1),
    CHECK (failures >= 0)
);

CREATE FUNCTION public.nobody_returns_while_leaving() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    IF EXISTS (SELECT FROM public.accounts_leaving
               WHERE account = (to_jsonb(NEW) ->> TG_ARGV[0])::bigint) THEN
        RAISE EXCEPTION 'this account is being deleted' USING ERRCODE = 'AC001';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER nobody_returns_while_leaving BEFORE UPDATE OF is_disabled, deleted_at ON public.users
    FOR EACH ROW WHEN ((OLD.is_disabled AND NOT NEW.is_disabled)
        OR (OLD.deleted_at IS NOT NULL AND NEW.deleted_at IS NULL))
    EXECUTE FUNCTION public.nobody_returns_while_leaving('id');

CREATE TRIGGER no_team_folder_returns_while_leaving BEFORE UPDATE OF deleted_at ON public.team_folders
    FOR EACH ROW WHEN (OLD.deleted_at IS NOT NULL AND NEW.deleted_at IS NULL)
    EXECUTE FUNCTION public.nobody_returns_while_leaving('account_id');

CREATE OR REPLACE FUNCTION public.remember_person_gone() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    INSERT INTO public.people_gone (person, gone_at, to_user, to_team)
    SELECT OLD.id, extract(epoch FROM now())::bigint, l.to_user, l.to_team
    FROM (SELECT) AS one LEFT JOIN public.accounts_leaving l ON l.account = OLD.id;
    INSERT INTO public.plugin_resources_left (number, person, was_alone)
    SELECT r.number, OLD.id, NOT EXISTS (
        SELECT 1 FROM public.plugin_resource_shares s
        WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
              = (r.tenant, r.plugin_id, r.kind, r.resource_id)
          AND s.user_id IS DISTINCT FROM OLD.id)
    FROM public.plugin_resources r
    WHERE r.number IN (
        SELECT number FROM public.plugin_resources WHERE owner_id = OLD.id
        UNION
        SELECT managed.number FROM public.plugin_resources managed
        JOIN public.plugin_resource_shares s USING (tenant, plugin_id, kind, resource_id)
        WHERE managed.shared AND s.user_id = OLD.id AND 'share' = ANY (s.actions));
    RETURN OLD;
END $$;
