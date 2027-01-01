ALTER TABLE public.accounts_leaving
    ADD COLUMN receiver bigint,
    ADD COLUMN folder bigint,
    ADD COLUMN earlier bigint,
    ADD COLUMN failed_in_a_row integer NOT NULL DEFAULT 0,
    ADD COLUMN failing_since bigint,
    ADD CHECK ((receiver IS NULL) = (folder IS NULL)),
    ADD CHECK ((receiver IS NULL) = (num_nonnulls(to_user, to_team) = 0));

ALTER TABLE public.shares ADD COLUMN handed_by bigint;

CREATE FUNCTION public.receives_files(account bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT EXISTS (SELECT FROM public.accounts_leaving WHERE $1 IN (receiver, earlier)) $$;

CREATE FUNCTION public.gives_files(account bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT EXISTS (SELECT FROM public.accounts_leaving l
        WHERE l.account = $1 AND coalesce(l.receiver, l.earlier) IS NOT NULL) $$;

CREATE FUNCTION public.home_of(node bigint) RETURNS bigint
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    WITH RECURSIVE up AS (
        SELECT n.parent_id, n.owner_id FROM public.nodes n WHERE n.id = $1
        UNION ALL
        SELECT n.parent_id, n.owner_id FROM public.nodes n JOIN up ON n.id = up.parent_id
    )
    SELECT up.owner_id FROM up WHERE up.parent_id IS NULL
$$;

CREATE FUNCTION public.waits_for(receiver bigint, node bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    WITH RECURSIVE up AS (
        SELECT n.parent_id, n.owner_id FROM public.nodes n WHERE n.id = $2
        UNION ALL
        SELECT n.parent_id, n.owner_id FROM public.nodes n JOIN up ON n.id = up.parent_id
    )
    SELECT EXISTS (SELECT FROM up JOIN public.accounts_leaving l ON l.account = up.owner_id
        WHERE up.parent_id IS NULL AND $1 IN (l.receiver, l.earlier))
$$;

CREATE FUNCTION public.held_with(account bigint) RETURNS SETOF bigint
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    SELECT $1
    UNION SELECT l.account FROM public.accounts_leaving l WHERE $1 IN (l.receiver, l.earlier)
    UNION SELECT unnest(array_remove(ARRAY[l.receiver, l.earlier], NULL))
        FROM public.accounts_leaving l WHERE l.account = $1
$$;

CREATE FUNCTION public.owns(person bigint, node bigint, owner bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT owner = person
        AND NOT (public.receives_files(person) AND public.waits_for(person, node)) $$;

CREATE FUNCTION public.receiver_is_gone(account bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT EXISTS (SELECT FROM public.accounts_leaving l
        WHERE l.account = $1 AND l.receiver IS NOT NULL
          AND NOT EXISTS (SELECT FROM public.users u
              WHERE u.id = l.receiver AND u.deleted_at IS NULL
                AND (l.to_team IS NULL OR EXISTS (SELECT FROM public.team_folders t
                    WHERE t.id = l.to_team AND t.deleted_at IS NULL)))) $$;

CREATE FUNCTION public.keeps_failing(account bigint, at bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT EXISTS (SELECT FROM public.accounts_leaving l
        WHERE l.account = $1 AND l.receiver IS NOT NULL
          AND l.failed_in_a_row >= 10 AND l.failing_since <= $2 - 3600) $$;

CREATE FUNCTION public.waiting_folders(receiver bigint) RETURNS TABLE(id bigint, is_open boolean)
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    WITH RECURSIVE leaving AS MATERIALIZED (
        SELECT l.account, l.receiver, l.earlier FROM public.accounts_leaving l
        WHERE $1 IN (l.receiver, l.earlier)
    ),
    folders AS MATERIALIZED (
        SELECT n.id, n.parent_id FROM public.nodes n
        WHERE n.is_dir
          AND n.owner_id IN (SELECT unnest(ARRAY[l.account, l.receiver, l.earlier]) FROM leaving l)
    ),
    given AS MATERIALIZED (
        SELECT s.node_id FROM public.shares s
        WHERE (s.user_id = $1
            OR s.group_id IN (SELECT m.group_id FROM public.group_members m WHERE m.user_id = $1))
          AND (s.expires_at IS NULL OR s.expires_at > extract(epoch FROM now()))
          AND EXISTS (SELECT FROM leaving)
    ),
    walk AS (
        SELECT home.id, FALSE AS is_open
        FROM leaving l JOIN public.nodes home ON home.owner_id = l.account AND home.parent_id IS NULL
        UNION ALL
        SELECT f.id, w.is_open OR f.id IN (SELECT g.node_id FROM given g)
        FROM walk w JOIN folders f ON f.parent_id = w.id
    )
    SELECT walk.id, walk.is_open FROM walk
$$;

CREATE FUNCTION public.entries_at_home(account bigint) RETURNS TABLE(files bigint, folders bigint)
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    WITH RECURSIVE holders AS MATERIALIZED (
        SELECT $1 AS id
        UNION
        SELECT unnest(ARRAY[l.receiver, l.earlier]) FROM public.accounts_leaving l WHERE l.account = $1
    ),
    folders AS MATERIALIZED (
        SELECT n.id, n.parent_id FROM public.nodes n
        WHERE n.is_dir AND n.owner_id IN (SELECT h.id FROM holders h)
    ),
    walk AS (
        SELECT home.id FROM public.nodes home WHERE home.owner_id = $1 AND home.parent_id IS NULL
        UNION ALL
        SELECT f.id FROM walk w JOIN folders f ON f.parent_id = w.id
    )
    SELECT count(*) FILTER (WHERE NOT n.is_dir), count(*) FILTER (WHERE n.is_dir)
    FROM public.nodes n
    WHERE n.owner_id IN (SELECT h.id FROM holders h) AND n.parent_id IN (SELECT w.id FROM walk w)
$$;

CREATE FUNCTION public.nobody_leaves_while_receiving() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    IF public.receives_files((to_jsonb(OLD) ->> TG_ARGV[0])::bigint) THEN
        RAISE EXCEPTION 'this account receives files' USING ERRCODE = 'AC002';
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END $$;

CREATE TRIGGER nobody_leaves_while_receiving BEFORE UPDATE OF deleted_at ON public.users
    FOR EACH ROW WHEN (OLD.deleted_at IS NULL AND NEW.deleted_at IS NOT NULL)
    EXECUTE FUNCTION public.nobody_leaves_while_receiving('id');

CREATE TRIGGER nobody_vanishes_while_receiving BEFORE DELETE ON public.users
    FOR EACH ROW EXECUTE FUNCTION public.nobody_leaves_while_receiving('id');

CREATE TRIGGER no_team_folder_leaves_while_receiving BEFORE UPDATE OF deleted_at ON public.team_folders
    FOR EACH ROW WHEN (OLD.deleted_at IS NULL AND NEW.deleted_at IS NOT NULL)
    EXECUTE FUNCTION public.nobody_leaves_while_receiving('account_id');

CREATE STATISTICS public.nodes_kind ON (lower(mime)) FROM public.nodes;

ANALYZE public.nodes;
