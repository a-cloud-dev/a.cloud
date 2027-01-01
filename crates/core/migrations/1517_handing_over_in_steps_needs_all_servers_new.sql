ALTER TABLE public.accounts_leaving
    ADD COLUMN receiver bigint,
    ADD COLUMN folder bigint,
    ADD COLUMN earlier bigint,
    ADD CHECK ((receiver IS NULL) = (folder IS NULL)),
    ADD CHECK ((receiver IS NULL) = (num_nonnulls(to_user, to_team) = 0));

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
    AS $$ SELECT EXISTS (SELECT FROM public.accounts_leaving l
        WHERE $1 IN (l.receiver, l.earlier) AND l.account = public.home_of($2)) $$;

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

CREATE OR REPLACE FUNCTION public.share_bits(uid bigint, node bigint, at bigint) RETURNS integer
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT CASE WHEN public.receives_files(uid) AND public.waits_for(uid, node) THEN 0
        ELSE share_bits_at(uid, node, at, 0) END $$;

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
