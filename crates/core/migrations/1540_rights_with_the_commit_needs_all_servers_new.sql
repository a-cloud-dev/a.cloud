CREATE UNLOGGED TABLE public.plugin_rights_pending (
    token text PRIMARY KEY DEFAULT gen_random_uuid()::text,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    change jsonb NOT NULL,
    expires_at timestamptz NOT NULL DEFAULT clock_timestamp() + interval '10 minutes'
);
CREATE INDEX plugin_rights_pending_expiry ON public.plugin_rights_pending (expires_at);
CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_rights_pending
    FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE FUNCTION acloud_plugin_host.resource_state(of_plugin text, of_tenant text, of_kind text, of_id text)
    RETURNS jsonb
    LANGUAGE sql STABLE
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
        SELECT jsonb_build_object('number', r.number, 'owner_id', r.owner_id, 'shared', r.shared,
            'created_at', r.created_at,
            'shares', coalesce((SELECT jsonb_agg(jsonb_build_object('id', s.id, 'user_id', s.user_id,
                    'group_id', s.group_id, 'everyone', s.everyone, 'actions', s.actions,
                    'created_by', s.created_by, 'created_at', s.created_at) ORDER BY s.id)
                FROM public.plugin_resource_shares s
                WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
                  AND s.resource_id = r.resource_id), '[]'::jsonb),
            'guard', (SELECT g.needs FROM public.plugin_live_guards g
                WHERE g.tenant = r.tenant AND g.plugin_id = r.plugin_id AND g.kind = r.kind
                  AND g.resource_id = r.resource_id))
        FROM public.plugin_resources r
        WHERE r.tenant = of_tenant AND r.plugin_id = of_plugin AND r.kind = of_kind
          AND r.resource_id = of_id
    $$;

CREATE FUNCTION acloud_plugin_host.rules_now(asker bigint) RETURNS text
    LANGUAGE sql STABLE
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
        SELECT md5(concat_ws('#',
            coalesce((SELECT string_agg(r::text, '|' ORDER BY r.id) FROM public.iam_rules r), ''),
            coalesce((SELECT string_agg(p::text, '|' ORDER BY p::text)
                FROM public.exposure_policies p), ''),
            coalesce((SELECT string_agg(z::text, '|' ORDER BY z.id)
                FROM public.network_zones z), ''),
            coalesce((SELECT u.is_admin::text FROM public.users u WHERE u.id = asker), ''),
            coalesce((SELECT string_agg(g.group_id::text, ',' ORDER BY g.group_id)
                FROM public.group_members g WHERE g.user_id = asker), '')))
    $$;

CREATE FUNCTION acloud_plugin_host.require_as_before(of_plugin text, of_tenant text, change jsonb)
    RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
DECLARE
    asker bigint := (change ->> 'asker')::bigint;
    capability_needed text;
BEGIN
    IF jsonb_typeof(change -> 'told') = 'object' THEN
        PERFORM 1 FROM public.plugin_work
            WHERE kind = 'event' AND name = 'person.removed' AND scope = change -> 'told' ->> 'scope'
              AND tenant = of_tenant AND plugin_id = of_plugin
              AND payload ->> 'source' = 'platform' AND payload ->> 'id' = change -> 'told' ->> 'event'
              AND claimed_until > (extract(epoch FROM clock_timestamp()) * 1000000)::bigint
              AND failed_at IS NULL
            FOR SHARE;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'the app is no longer told of this person'
                USING ERRCODE = 'serialization_failure';
        END IF;
    END IF;
    IF change ->> 'rules' <> acloud_plugin_host.rules_now(asker) THEN
        RAISE EXCEPTION 'what decides about access changed meanwhile'
            USING ERRCODE = 'serialization_failure';
    END IF;
    IF asker IS NULL THEN
        RETURN;
    END IF;
    PERFORM 1 FROM public.users WHERE id = asker AND NOT is_disabled FOR SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'the account is disabled' USING ERRCODE = 'insufficient_privilege';
    END IF;
    FOR capability_needed IN
        SELECT 'acloud:platform/authorization'
        UNION ALL
        SELECT 'acloud:platform/directory' WHERE (change ->> 'directory')::boolean
    LOOP
        PERFORM 1 FROM public.plugin_component_grants
            WHERE scope = change ->> 'scope' AND plugin_id = of_plugin
              AND capability = capability_needed AND resource = ''
            FOR SHARE;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'the app no longer holds %', capability_needed
                USING ERRCODE = 'insufficient_privilege';
        END IF;
    END LOOP;
END $$;

CREATE FUNCTION acloud_plugin_host.require_receivers(
    earlier jsonb, later jsonb, is_farewell boolean)
    RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
DECLARE
    wanted bigint[];
    found_now bigint;
BEGIN
    SELECT coalesce(array_agg(DISTINCT named.person), '{}') INTO wanted FROM (
        SELECT (later ->> 'owner_id')::bigint AS person
        WHERE later ->> 'owner_id' IS DISTINCT FROM earlier ->> 'owner_id'
        UNION ALL
        SELECT (added ->> 'user_id')::bigint FROM (
            SELECT value AS added FROM jsonb_array_elements(later -> 'shares')
            EXCEPT
            SELECT value FROM jsonb_array_elements(coalesce(earlier -> 'shares', '[]'::jsonb))
        ) AS changed
    ) AS named
    WHERE named.person IS NOT NULL;
    SELECT count(*) INTO found_now FROM (
        SELECT 1 FROM public.users
            WHERE id = ANY (wanted) AND NOT is_disabled AND NOT (is_farewell AND is_team)
            ORDER BY id
            FOR SHARE) AS there;
    IF found_now <> cardinality(wanted) THEN
        RAISE EXCEPTION 'they can no longer receive it'
            USING ERRCODE = 'serialization_failure';
    END IF;
END $$;

CREATE FUNCTION acloud_plugin_host.require_manager(
    of_plugin text, of_tenant text, of_kind text, of_id text)
    RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
BEGIN
    PERFORM 1 FROM public.plugin_resource_shares s
        WHERE s.tenant = of_tenant AND s.plugin_id = of_plugin AND s.kind = of_kind
          AND s.resource_id = of_id AND 'share' = ANY (s.actions)
          AND (s.everyone
               OR EXISTS (SELECT 1 FROM public.users u
                   WHERE u.id = s.user_id AND NOT u.is_disabled AND u.deleted_at IS NULL)
               OR EXISTS (SELECT 1 FROM public.group_members m
                   JOIN public.users u ON u.id = m.user_id
                   WHERE m.group_id = s.group_id AND NOT u.is_disabled
                     AND u.deleted_at IS NULL));
    IF NOT FOUND THEN
        RAISE EXCEPTION 'a shared resource keeps at least one person who may share it'
            USING ERRCODE = 'serialization_failure';
    END IF;
END $$;

CREATE FUNCTION acloud_plugin_host.forget_entries_of_let_go(
    of_plugin text, of_tenant text, resources jsonb)
    RETURNS void
    LANGUAGE sql
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
        WITH let_go AS (
            SELECT DISTINCT one ->> 'kind' AS kind, one ->> 'id' AS id
            FROM jsonb_array_elements(resources) AS one
            WHERE one ->> 'left' IS NOT NULL AND jsonb_typeof(one -> 'after') = 'null'),
        named AS (
            SELECT DISTINCT e.id
            FROM public.plugin_search_entries e
            CROSS JOIN LATERAL jsonb_array_elements(e.about) AS named_thing(part)
            JOIN let_go g ON g.kind = part ->> 'kind' AND g.id = part ->> 'id'
            WHERE e.tenant = of_tenant AND e.plugin_id = of_plugin
              AND EXISTS (SELECT 1 FROM let_go)),
        gone AS (
            DELETE FROM public.plugin_search_entries e USING named n WHERE e.id = n.id
            RETURNING e.id)
        DELETE FROM public.search_doc d USING gone WHERE d.kind = 9 AND d.ref_id = gone.id
    $$;

CREATE FUNCTION acloud_plugin_host.write_rights(of_plugin text, of_tenant text, change jsonb)
    RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
DECLARE
    one jsonb;
    earlier jsonb;
    later jsonb;
    of_kind text;
    of_id text;
BEGIN
    IF change ->> 'replay' IS NULL THEN
        PERFORM acloud_plugin_host.require_as_before(of_plugin, of_tenant, change);
    END IF;
    FOR one IN SELECT value FROM jsonb_array_elements(change -> 'resources')
        ORDER BY (value ->> 'kind') COLLATE "C", (value ->> 'id') COLLATE "C"
    LOOP
        of_kind := one ->> 'kind';
        of_id := one ->> 'id';
        earlier := nullif(one -> 'before', 'null'::jsonb);
        later := nullif(one -> 'after', 'null'::jsonb);
        PERFORM 1 FROM public.plugin_resources
            WHERE tenant = of_tenant AND plugin_id = of_plugin AND kind = of_kind
              AND resource_id = of_id
            FOR UPDATE;
        PERFORM 1 FROM public.plugin_resource_shares
            WHERE tenant = of_tenant AND plugin_id = of_plugin AND kind = of_kind
              AND resource_id = of_id
            ORDER BY id FOR UPDATE;
        IF acloud_plugin_host.resource_state(of_plugin, of_tenant, of_kind, of_id)
            IS DISTINCT FROM earlier THEN
            RAISE EXCEPTION 'the rights of % % changed meanwhile', of_kind, of_id
                USING ERRCODE = 'serialization_failure';
        END IF;
        IF one ->> 'left' IS NOT NULL AND (
            NOT EXISTS (SELECT 1 FROM public.plugin_resources_left
                WHERE number = (earlier ->> 'number')::bigint AND person = (one ->> 'left')::bigint)
            OR EXISTS (SELECT 1 FROM public.plugin_resources_kept
                WHERE number = (earlier ->> 'number')::bigint AND decided = 'delete')) THEN
            RAISE EXCEPTION 'what becomes of % % was settled meanwhile', of_kind, of_id
                USING ERRCODE = 'serialization_failure';
        END IF;
        IF earlier IS NOT NULL AND earlier -> 'number' IS DISTINCT FROM later -> 'number' THEN
            DELETE FROM public.plugin_resources
                WHERE tenant = of_tenant AND plugin_id = of_plugin AND kind = of_kind
                  AND resource_id = of_id;
            earlier := NULL;
        END IF;
        CONTINUE WHEN later IS NULL;
        IF change ->> 'replay' IS NULL THEN
            PERFORM acloud_plugin_host.require_receivers(earlier, later, one ->> 'left' IS NOT NULL);
        END IF;
        IF earlier IS NULL THEN
            INSERT INTO public.plugin_resources
                (number, tenant, plugin_id, kind, resource_id, owner_id, shared, created_at)
            OVERRIDING SYSTEM VALUE
            VALUES ((later ->> 'number')::bigint, of_tenant, of_plugin, of_kind, of_id,
                (later ->> 'owner_id')::bigint, (later ->> 'shared')::boolean,
                (later ->> 'created_at')::bigint);
        ELSE
            UPDATE public.plugin_resources
                SET owner_id = (later ->> 'owner_id')::bigint,
                    shared = (later ->> 'shared')::boolean
                WHERE tenant = of_tenant AND plugin_id = of_plugin AND kind = of_kind
                  AND resource_id = of_id
                  AND (owner_id, shared) IS DISTINCT FROM
                      ((later ->> 'owner_id')::bigint, (later ->> 'shared')::boolean);
        END IF;
        DELETE FROM public.plugin_resource_shares s
            WHERE s.tenant = of_tenant AND s.plugin_id = of_plugin AND s.kind = of_kind
              AND s.resource_id = of_id
              AND NOT EXISTS (SELECT 1 FROM jsonb_array_elements(later -> 'shares') kept
                  WHERE (kept ->> 'id')::bigint = s.id);
        UPDATE public.plugin_resource_shares s
            SET actions = ARRAY(SELECT jsonb_array_elements_text(kept -> 'actions'))
            FROM jsonb_array_elements(later -> 'shares') kept
            WHERE s.id = (kept ->> 'id')::bigint AND s.tenant = of_tenant AND s.plugin_id = of_plugin
              AND s.actions IS DISTINCT FROM ARRAY(SELECT jsonb_array_elements_text(kept -> 'actions'));
        INSERT INTO public.plugin_resource_shares
            (id, tenant, plugin_id, kind, resource_id, user_id, group_id, everyone, actions,
             created_by, created_at)
        OVERRIDING SYSTEM VALUE
        SELECT (kept ->> 'id')::bigint, of_tenant, of_plugin, of_kind, of_id,
            (kept ->> 'user_id')::bigint, (kept ->> 'group_id')::bigint,
            (kept ->> 'everyone')::boolean,
            ARRAY(SELECT jsonb_array_elements_text(kept -> 'actions')),
            (kept ->> 'created_by')::bigint, (kept ->> 'created_at')::bigint
        FROM jsonb_array_elements(later -> 'shares') kept
        WHERE NOT EXISTS (SELECT 1 FROM public.plugin_resource_shares s
            WHERE s.id = (kept ->> 'id')::bigint);
        IF change ->> 'replay' IS NULL AND one ->> 'left' IS NULL AND (later ->> 'shared')::boolean
            AND later -> 'shares' IS DISTINCT FROM earlier -> 'shares' THEN
            PERFORM acloud_plugin_host.require_manager(of_plugin, of_tenant, of_kind, of_id);
        END IF;
        IF jsonb_typeof(later -> 'guard') = 'object'
            AND later -> 'guard' IS DISTINCT FROM earlier -> 'guard' THEN
            INSERT INTO public.plugin_live_guards (tenant, plugin_id, kind, resource_id, needs)
            VALUES (of_tenant, of_plugin, of_kind, of_id, later -> 'guard')
            ON CONFLICT (tenant, plugin_id, kind, resource_id)
            DO UPDATE SET needs = excluded.needs
            WHERE plugin_live_guards.needs IS DISTINCT FROM excluded.needs;
        END IF;
        IF one ->> 'left' IS NOT NULL THEN
            DELETE FROM public.plugin_resources_kept WHERE number = (later ->> 'number')::bigint;
            DELETE FROM public.plugin_resources_left WHERE number = (later ->> 'number')::bigint;
        END IF;
    END LOOP;
    IF change ->> 'replay' IS NULL THEN
        PERFORM acloud_plugin_host.forget_entries_of_let_go(
            of_plugin, of_tenant, change -> 'resources');
    END IF;
    INSERT INTO public.plugin_people (tenant, plugin_id, person_id)
    SELECT of_tenant, of_plugin, person::bigint
    FROM jsonb_array_elements_text(coalesce(change -> 'met', '[]'::jsonb)) AS named(person)
    ON CONFLICT DO NOTHING;
    INSERT INTO public.audit_events
        (at, actor_id, actor_name, action, outcome, object_type, object_id, object_label, ip,
         user_agent, details)
    SELECT extract(epoch FROM clock_timestamp())::bigint, event.actor_id,
        coalesce((SELECT username FROM public.users WHERE id = event.actor_id), ''),
        event.action, event.outcome, event.object_type, event.object_id, event.object_label,
        '', '', event.details
    FROM jsonb_to_recordset(change -> 'audit') AS event(actor_id bigint, action text,
        outcome text, object_type text, object_id text, object_label text, details jsonb);
    IF change ->> 'replay' IS NULL
        AND change ->> 'rules' <> acloud_plugin_host.rules_now((change ->> 'asker')::bigint) THEN
        RAISE EXCEPTION 'what decides about access changed meanwhile'
            USING ERRCODE = 'serialization_failure';
    END IF;
END $$;

CREATE FUNCTION acloud_plugin_host.apply(of_token text) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE
    app_id text;
    app_tenant text;
    held jsonb;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION 'rights are applied under read committed only'
            USING ERRCODE = 'insufficient_privilege';
    END IF;
    SELECT plugin_id, tenant INTO app_id, app_tenant
        FROM public.plugin_sql_logins WHERE role_name = session_user;
    DELETE FROM public.plugin_rights_pending
        WHERE token = of_token AND plugin_id = app_id AND tenant = app_tenant
          AND expires_at > clock_timestamp()
        RETURNING change INTO held;
    IF held IS NULL THEN
        RAISE EXCEPTION 'no rights are waiting under this token'
            USING ERRCODE = 'insufficient_privilege';
    END IF;
    PERFORM acloud_plugin_host.write_rights(app_id, app_tenant, held);
END $$;

REVOKE ALL ON FUNCTION acloud_plugin_host.resource_state(text, text, text, text) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.write_rights(text, text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.apply(text) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.rules_now(bigint) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.require_as_before(text, text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.require_receivers(jsonb, jsonb, boolean) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.require_manager(text, text, text, text) FROM PUBLIC;
REVOKE ALL ON FUNCTION acloud_plugin_host.forget_entries_of_let_go(text, text, jsonb) FROM PUBLIC;

DO $$
DECLARE
    login text;
BEGIN
    FOR login IN SELECT l.role_name FROM public.plugin_sql_logins l
        JOIN pg_roles r ON r.rolname = l.role_name
    LOOP
        EXECUTE format('GRANT EXECUTE ON FUNCTION acloud_plugin_host.apply(text) TO %I', login);
    END LOOP;
END $$;
