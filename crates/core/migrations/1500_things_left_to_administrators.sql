CREATE TABLE public.plugin_resources_kept (
    number bigint PRIMARY KEY REFERENCES public.plugin_resources (number) ON DELETE CASCADE,
    name text CHECK (length(name) BETWEEN 1 AND 120),
    size bigint CHECK (size >= 0),
    left_at bigint NOT NULL,
    decided text CHECK (decided IN ('given', 'delete')),
    to_person bigint,
    decided_at bigint,
    CHECK ((decided IS NULL) = (decided_at IS NULL)),
    CHECK ((to_person IS NOT NULL) = (decided IS NOT DISTINCT FROM 'given'))
);

ALTER TABLE public.plugin_resources_left ADD COLUMN held_at bigint,
    ADD COLUMN told_again_at bigint;

CREATE FUNCTION public.tell_app_of_decision(of_number bigint, is_again boolean) RETURNS void
    LANGUAGE sql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
    WITH decision AS (
        SELECT r.tenant, r.plugin_id, r.number::text AS job_key,
            CASE k.decided WHEN 'given' THEN 'thing.handed-over' ELSE 'thing.deleted' END AS name,
            jsonb_build_object('kind', r.kind, 'id', r.resource_id) AS subject,
            (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros
        FROM public.plugin_resources_kept k
        JOIN public.plugin_resources r USING (number)
        JOIN public.plugins p ON p.id = r.plugin_id
        WHERE k.number = of_number AND k.decided IS NOT NULL
    ),
    waiting AS (
        SELECT 1 FROM public.plugin_work w
        JOIN decision d USING (tenant, plugin_id, name, job_key)
        WHERE w.scope = d.tenant AND w.kind = 'event' AND w.failed_at IS NULL
    ),
    given_up AS (
        DELETE FROM public.plugin_work w USING decision d
        WHERE (w.scope, w.tenant, w.plugin_id, w.kind, w.name, w.job_key)
              = (d.tenant, d.tenant, d.plugin_id, 'event', d.name, d.job_key)
          AND w.failed_at IS NOT NULL
    )
    INSERT INTO public.plugin_work
        (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
    SELECT tenant, tenant, plugin_id, 'event', name, job_key,
        jsonb_build_object('id', gen_random_uuid()::text, 'source', 'platform',
            'subject', subject, 'at', micros)
            || CASE WHEN is_again THEN '{"again": true}'::jsonb ELSE '{}'::jsonb END,
        micros, micros
    FROM decision
    WHERE NOT EXISTS (SELECT 1 FROM waiting)
    ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key,
        (CASE WHEN kind = 'job' THEN coalesce(agent_key, 0) ELSE 0 END))
        WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
        DO NOTHING
$$;

REVOKE ALL ON FUNCTION public.tell_app_of_decision(bigint, boolean) FROM PUBLIC;

CREATE FUNCTION public.plugin_resource_decided() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    DELETE FROM public.plugin_work w USING public.plugin_resources r
    WHERE r.number = NEW.number
      AND (w.scope, w.tenant, w.plugin_id, w.kind, w.job_key)
          = (r.tenant, r.tenant, r.plugin_id, 'event', r.number::text)
      AND w.name IN ('thing.handed-over', 'thing.deleted')
      AND w.payload ->> 'source' = 'platform';
    PERFORM public.tell_app_of_decision(NEW.number, false);
    RETURN NULL;
END $$;

CREATE TRIGGER decided_tells_the_app AFTER UPDATE OF decided, to_person ON public.plugin_resources_kept
    FOR EACH ROW WHEN ((NEW.decided, NEW.to_person) IS DISTINCT FROM (OLD.decided, OLD.to_person))
    EXECUTE FUNCTION public.plugin_resource_decided();
