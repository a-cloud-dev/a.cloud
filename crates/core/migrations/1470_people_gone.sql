CREATE TABLE public.people_gone (
    person bigint PRIMARY KEY,
    gone_at bigint NOT NULL,
    to_user bigint,
    to_team bigint,
    CHECK (num_nonnulls(to_user, to_team) <= 1)
);

CREATE TABLE public.plugin_resources_left (
    number bigint NOT NULL REFERENCES public.plugin_resources (number) ON DELETE CASCADE,
    person bigint NOT NULL REFERENCES public.people_gone (person) ON DELETE CASCADE,
    was_alone boolean NOT NULL,
    PRIMARY KEY (person, number)
);

CREATE INDEX plugin_resources_left_number ON public.plugin_resources_left (number);

CREATE FUNCTION public.remember_person_gone() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE
    fate jsonb := nullif(current_setting('acloud.fate', true), '')::jsonb;
BEGIN
    IF (fate ->> 'person')::bigint IS DISTINCT FROM OLD.id THEN
        fate := '{}'::jsonb;
    END IF;
    INSERT INTO public.people_gone (person, gone_at, to_user, to_team)
    VALUES (OLD.id, extract(epoch FROM now())::bigint,
        (fate ->> 'user')::bigint, (fate ->> 'team')::bigint);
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

CREATE TRIGGER users_gone_remembered BEFORE DELETE ON public.users
    FOR EACH ROW WHEN (NOT OLD.is_team) EXECUTE FUNCTION public.remember_person_gone();

INSERT INTO public.people_gone (person, gone_at)
SELECT e.object_id::bigint, max(e.at)
FROM public.audit_events e
WHERE e.action IN ('admin.user.delete', 'admin.user.purge') AND e.outcome = 'ok'
  AND e.object_type = 'user' AND e.object_id ~ '^[1-9][0-9]{0,17}$'
  AND NOT EXISTS (SELECT 1 FROM public.users u WHERE u.id = e.object_id::bigint)
GROUP BY e.object_id::bigint;
