CREATE FUNCTION public.plugin_work_announce_groups(changed bigint[]) RETURNS void
    LANGUAGE sql SET search_path = pg_catalog, pg_temp AS $$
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
    ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key)
        WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
        DO UPDATE SET run_at = excluded.run_at
$$;

REVOKE ALL ON FUNCTION public.plugin_work_announce_groups(bigint[]) FROM PUBLIC;

CREATE FUNCTION public.group_members_changed() RETURNS trigger
    LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    PERFORM public.plugin_work_announce_groups(ARRAY(SELECT DISTINCT group_id FROM touched));
    RETURN NULL;
END $$;

CREATE FUNCTION public.group_member_switched() RETURNS trigger
    LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    PERFORM public.plugin_work_announce_groups(ARRAY(
        SELECT group_id FROM public.group_members WHERE user_id = NEW.id));
    RETURN NULL;
END $$;

CREATE TRIGGER group_members_came AFTER INSERT ON group_members
    REFERENCING NEW TABLE AS touched
    FOR EACH STATEMENT EXECUTE FUNCTION public.group_members_changed();
CREATE TRIGGER group_members_left AFTER DELETE ON group_members
    REFERENCING OLD TABLE AS touched
    FOR EACH STATEMENT EXECUTE FUNCTION public.group_members_changed();
CREATE TRIGGER users_switched_for_groups AFTER UPDATE OF is_disabled ON users
    FOR EACH ROW WHEN (NEW.is_disabled IS DISTINCT FROM OLD.is_disabled)
    EXECUTE FUNCTION public.group_member_switched();
