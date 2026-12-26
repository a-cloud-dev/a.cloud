SET LOCAL check_function_bodies = false;

CREATE SCHEMA acloud_plugin_host;

CREATE EXTENSION IF NOT EXISTS btree_gin WITH SCHEMA public;

CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA public;

CREATE EXTENSION IF NOT EXISTS unaccent WITH SCHEMA public;

CREATE FUNCTION acloud_plugin_host.emit(of_scope text, effects jsonb) RETURNS void
    LANGUAGE sql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
        SELECT acloud_plugin_host.put(plugin_id, tenant, of_scope, effects)
        FROM public.plugin_sql_logins WHERE role_name = session_user
    $$;

CREATE FUNCTION acloud_plugin_host.put(of_plugin text, of_tenant text, of_scope text, effects jsonb) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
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
            UPDATE public.plugin_blobs SET is_kept = (effect ->> 'kind' = 'keep'),
                is_used = is_used OR effect ->> 'kind' = 'release'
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
            DELETE FROM public.plugin_keys
            WHERE tenant = of_tenant AND plugin_id = of_plugin AND name = effect ->> 'key';
            IF FOUND THEN
                INSERT INTO public.audit_events (at, actor_id, actor_name, action, outcome,
                    object_type, object_id, object_label, ip, user_agent, details)
                VALUES (micros / 1000000, NULL, '', 'component.key_delete', 'ok', 'component',
                    of_plugin, of_plugin, '', '',
                    jsonb_build_object('name', effect ->> 'key', 'tenant', of_tenant));
            END IF;
        ELSIF effect ->> 'kind' = 'live' THEN
            PERFORM pg_notify('acloud_plugin_live', jsonb_build_object('tenant', of_tenant,
                'plugin', of_plugin, 'subject', effect -> 'payload' -> 'subject')::text);
        ELSIF effect ->> 'kind' = 'tell' THEN
            PERFORM pg_notify('acloud_plugin_news', jsonb_build_object('tenant', of_tenant,
                'plugin', of_plugin, 'name', effect -> 'payload' -> 'name',
                'text', effect -> 'payload' -> 'text')::text);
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

CREATE FUNCTION acloud_plugin_host.record_migration(bigint, text, text, text, bigint, bigint) RETURNS void
    LANGUAGE sql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $_$
        INSERT INTO public.plugin_sql_migrations
            (plugin_id, number, name, statements, checksum, compatible_from, applied_at)
        SELECT plugin_id, $1, $2, $3, $4, $5, $6 FROM public.plugin_sql_schemas
        WHERE migrator_role = session_user
    $_$;

CREATE FUNCTION acloud_plugin_host.tenant() RETURNS text
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$ SELECT tenant FROM public.plugin_sql_logins WHERE role_name = session_user $$;

CREATE FUNCTION public.announce_plugin_work() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    PERFORM pg_notify('acloud_plugin_work', '');
    RETURN NULL;
END $$;

CREATE FUNCTION public.audit_events_append_only() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF current_setting('acloud.audit_purge', true) = 'on' AND TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'the audit log is append only' USING ERRCODE = 'insufficient_privilege';
END
$$;

CREATE FUNCTION public.drop_plugin_artwork() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    DELETE FROM plugin_artwork WHERE owner = 'plugin' AND app = OLD.id;
    RETURN OLD;
END $$;

CREATE FUNCTION public.drop_registry_artwork() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    DELETE FROM plugin_artwork WHERE owner = 'registry:' || OLD.id;
    RETURN OLD;
END $$;

CREATE FUNCTION public.end_logins_of(target bigint) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
    UPDATE users SET remember_token = NULL WHERE id = target AND remember_token IS NOT NULL;
    DELETE FROM login_sessions WHERE user_id = target;
    DELETE FROM sign_in_steps WHERE user_id = target;
END;
$$;

CREATE FUNCTION public.factor_added() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    PERFORM end_logins_of(NEW.user_id);
    RETURN NEW;
END;
$$;

CREATE FUNCTION public.fresh_etag() RETURNS text
    LANGUAGE sql PARALLEL SAFE
    AS $$
    SELECT replace(gen_random_uuid()::text, '-', '')
$$;

CREATE FUNCTION public.grant_bits(sharer bigint, node bigint, perms integer, at bigint, depth integer) RETURNS integer
    LANGUAGE sql STABLE
    AS $$
    SELECT CASE
        WHEN (SELECT owner_id FROM nodes WHERE id = node) = sharer THEN perms
        WHEN depth >= 4 THEN 0
        ELSE COALESCE((
            SELECT CASE WHEN b & 16 = 16 THEN perms & b ELSE 0 END
            FROM (SELECT share_bits_at(sharer, node, at, depth + 1) AS b) x
        ), 0)
    END
$$;

CREATE FUNCTION public.group_member_switched() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    PERFORM public.plugin_work_announce_groups(ARRAY(
        SELECT group_id FROM public.group_members WHERE user_id = NEW.id));
    RETURN NULL;
END $$;

CREATE FUNCTION public.group_members_changed() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    PERFORM public.plugin_work_announce_groups(ARRAY(SELECT DISTINCT group_id FROM touched));
    RETURN NULL;
END $$;

CREATE FUNCTION public.guard_component_identity() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF NEW.runtime IS DISTINCT FROM OLD.runtime
        AND (NEW.runtime = 'component' OR OLD.runtime = 'component') THEN
        RAISE EXCEPTION 'cannot change component identity runtime' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.runtime = 'component' AND
        (NEW.enabled, NEW.status) IS DISTINCT FROM (OLD.enabled, OLD.status) THEN
        NEW.component_generation := OLD.component_generation + 1;
    END IF;
    RETURN NEW;
END $$;

CREATE FUNCTION public.mark_dead_blob() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF old.blob IS NOT NULL THEN
        INSERT INTO dead_blobs (blob, dead_since)
        VALUES (old.blob, extract(epoch FROM now())::bigint)
        ON CONFLICT (blob) DO NOTHING;
    END IF;
    RETURN NULL;
END
$$;

CREATE FUNCTION public.node_has_ancestor(node bigint, ancestor bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    WITH RECURSIVE up AS (
        SELECT parent_id FROM nodes WHERE id = node
        UNION ALL
        SELECT n.parent_id FROM nodes n JOIN up ON n.id = up.parent_id
    )
    SELECT EXISTS (SELECT 1 FROM up WHERE parent_id = ancestor)
$$;

CREATE FUNCTION public.node_is_reachable(node bigint) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    WITH RECURSIVE up AS (
        SELECT parent_id, trashed_at FROM nodes WHERE id = node
        UNION ALL
        SELECT n.parent_id, n.trashed_at FROM nodes n JOIN up ON n.id = up.parent_id
    )
    SELECT count(*) > 0 AND bool_and(trashed_at IS NULL) FROM up
$$;

CREATE FUNCTION public.nodes_counted_in() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    INSERT INTO file_counts (owner_id, nodes)
        SELECT owner_id, count(*) FROM added GROUP BY owner_id
    ON CONFLICT (owner_id) DO UPDATE SET nodes = file_counts.nodes + excluded.nodes;
    RETURN NULL;
END
$$;

CREATE FUNCTION public.nodes_counted_out() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    UPDATE file_counts f SET nodes = f.nodes - c.n
    FROM (SELECT owner_id, count(*) AS n FROM removed GROUP BY owner_id) c WHERE f.owner_id = c.owner_id;
    RETURN NULL;
END
$$;

CREATE FUNCTION public.plugin_notify(of_plugin text, of_tenant text, of_key text, notice jsonb) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE
    people bigint[] := ARRAY(SELECT value::bigint
        FROM jsonb_array_elements_text(notice -> 'recipients'));
BEGIN
    DELETE FROM public.suite_notifications
    WHERE app = of_plugin AND plugin_tenant = of_tenant AND plugin_key = of_key
      AND user_id = ANY(people);
    INSERT INTO public.suite_notifications (user_id, app, kind, title, titles, details, href,
        created_at, plugin_tenant, plugin_about, plugin_key)
    SELECT u.id, of_plugin, notice ->> 'kind', notice ->> 'title', notice -> 'titles',
        notice -> 'details', notice ->> 'href', extract(epoch FROM clock_timestamp())::bigint,
        of_tenant, notice -> 'about', of_key
    FROM public.users u
    WHERE u.id = ANY(people) AND NOT EXISTS (
        SELECT 1 FROM public.notification_preferences p
        WHERE p.user_id = u.id AND p.app = of_plugin AND NOT p.enabled);
END $$;

CREATE FUNCTION public.plugin_outgoing(manifest jsonb) RETURNS TABLE(capability text, resource text, name text, host text, port integer)
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
    SELECT CASE h WHEN 'any' THEN 'outbound-any' ELSE 'outbound' END,
           CASE h WHEN 'any' THEN p ELSE h || ':' || p END,
           c.key, h, p::integer
    FROM jsonb_each(COALESCE(manifest -> 'connects', '{}')) c
    CROSS JOIN LATERAL jsonb_array_elements_text(c.value -> 'ports') p
    CROSS JOIN LATERAL jsonb_array_elements_text(
        CASE jsonb_typeof(c.value -> 'hosts') WHEN 'array' THEN c.value -> 'hosts'
             ELSE jsonb_build_array(c.value -> 'hosts') END) h
    UNION ALL
    SELECT 'lookups', '', '', '', 0
    WHERE manifest ? 'lookups'
$$;

CREATE FUNCTION public.plugin_work_announce_groups(changed bigint[]) RETURNS void
    LANGUAGE sql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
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

CREATE FUNCTION public.plugin_work_announce_removal() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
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

CREATE FUNCTION public.raise_plugin_rights_revision() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
DECLARE
    raised bigint;
BEGIN
    IF current_setting('acloud.rights_raised', true) = pg_current_xact_id()::text THEN
        RETURN NULL;
    END IF;
    UPDATE public.plugin_rights_revision SET revision = revision + 1 RETURNING revision INTO raised;
    PERFORM set_config('acloud.rights_raised', pg_current_xact_id()::text, true);
    PERFORM pg_notify('acloud_plugin_rights', raised::text);
    RETURN NULL;
END $$;

CREATE FUNCTION public.recheck_session() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'c:' || OLD.user_id);
    RETURN NULL;
END
$$;

CREATE FUNCTION public.recheck_user() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'c:' || NEW.id);
    RETURN NULL;
END
$$;

CREATE FUNCTION public.refuse_component_generation_change() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    RAISE EXCEPTION 'deployment generations and publishers are immutable' USING ERRCODE = 'check_violation';
END $$;

CREATE FUNCTION public.refuse_row_of_absent_app() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    PERFORM 1 FROM public.plugins WHERE id = NEW.app FOR KEY SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'the app % is not installed', NEW.app
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE FUNCTION public.refuse_row_of_absent_plugin() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    PERFORM 1 FROM public.plugins WHERE id = NEW.plugin_id FOR KEY SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'the app % is not installed', NEW.plugin_id
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE FUNCTION public.release_component_asset_blobs() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    INSERT INTO dead_blobs (blob, dead_since)
    SELECT blob, extract(epoch FROM now())::bigint
    FROM unnest(ARRAY[OLD.blob_hash, OLD.br_blob_hash]) AS released(blob)
    WHERE blob IS NOT NULL
    ON CONFLICT (blob) DO NOTHING;
    RETURN OLD;
END $$;

CREATE FUNCTION public.release_component_blob() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    INSERT INTO dead_blobs (blob, dead_since)
    VALUES (OLD.blob_hash, extract(epoch FROM now())::bigint)
    ON CONFLICT (blob) DO NOTHING;
    RETURN OLD;
END $$;

CREATE FUNCTION public.release_live_document() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    DELETE FROM plugin_live_documents
    WHERE tenant = OLD.tenant AND plugin_id = OLD.plugin_id
      AND kind = OLD.kind AND resource_id = OLD.resource_id;
    RETURN OLD;
END $$;

CREATE FUNCTION public.search_nodes_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        PERFORM search_touch(1::smallint, OLD.id, 2::smallint, 0::smallint, 0);
        RETURN OLD;
    END IF;
    IF NEW.parent_id IS NULL THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' THEN
        IF NEW.is_dir
            AND (NEW.name <> OLD.name OR NEW.parent_id IS DISTINCT FROM OLD.parent_id
                 OR NEW.trashed_at IS DISTINCT FROM OLD.trashed_at OR NEW.owner_id <> OLD.owner_id) THEN
            PERFORM search_touch(1::smallint, NEW.id, 3::smallint, 0::smallint, 0);
            RETURN NEW;
        END IF;
    END IF;
    PERFORM search_touch(1::smallint, NEW.id, 1::smallint, 0::smallint, 0);
    RETURN NEW;
END $$;

CREATE FUNCTION public.search_touch(k smallint, r bigint, o smallint, l smallint, delay integer) RETURNS void
    LANGUAGE sql
    AS $$
    INSERT INTO search_outbox (kind, ref_id, op, lane, run_after, created_at)
    VALUES (k, r, o, l, extract(epoch FROM clock_timestamp())::BIGINT + delay,
            extract(epoch FROM clock_timestamp())::BIGINT)
    ON CONFLICT (kind, ref_id, lane) WHERE claimed_by IS NULL DO UPDATE SET
        op = CASE WHEN search_outbox.op = 2 OR EXCLUDED.op = 2 THEN 2
                  ELSE greatest(search_outbox.op, EXCLUDED.op) END,
        run_after = least(search_outbox.run_after, EXCLUDED.run_after)
$$;

CREATE FUNCTION public.share_bits(uid bigint, node bigint, at bigint) RETURNS integer
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT share_bits_at(uid, node, at, 0) $$;

CREATE FUNCTION public.share_bits_at(uid bigint, node bigint, at bigint, depth integer) RETURNS integer
    LANGUAGE sql STABLE
    AS $$
    WITH RECURSIVE up AS (
        SELECT id, parent_id, trashed_at FROM nodes WHERE id = node
        UNION ALL
        SELECT n.id, n.parent_id, n.trashed_at FROM nodes n JOIN up ON n.id = up.parent_id
    )
    SELECT CASE WHEN bool_and(trashed_at IS NULL) THEN COALESCE((
        SELECT bit_or(grant_bits(s.sharer_id, s.node_id, s.permissions, at, depth))
        FROM shares s
        WHERE s.node_id IN (SELECT id FROM up)
          AND (s.expires_at IS NULL OR s.expires_at > at)
          AND (s.user_id = uid OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = uid))
    ), 0) ELSE 0 END FROM up
$$;

CREATE FUNCTION public.tell_badge() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'b:' || told.user_id || ':' || told.app)
    FROM (SELECT DISTINCT user_id, app FROM changed WHERE plugin_tenant = 'default') AS told;
    RETURN NULL;
EXCEPTION WHEN OTHERS THEN
    RAISE WARNING 'a badge signal was lost: %', SQLERRM;
    RETURN NULL;
END
$$;

CREATE FUNCTION public.tell_news() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'n:' || NEW.user_id);
    RETURN NULL;
END
$$;

CREATE FUNCTION public.tell_plugin_room_rights() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    PERFORM pg_notify('acloud_plugin_room_rights', 'changed');
    RETURN NULL;
END $$;

CREATE FUNCTION public.users_end_sessions() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    NEW.remember_token := NULL;
    DELETE FROM login_sessions WHERE user_id = NEW.id;
    DELETE FROM sign_in_steps WHERE user_id = NEW.id;
    RETURN NEW;
END
$$;

CREATE FUNCTION public.versions_counted_in() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    INSERT INTO file_counts (owner_id, version_bytes)
        SELECT owner_id, sum(size) FROM added GROUP BY owner_id
    ON CONFLICT (owner_id) DO UPDATE SET version_bytes = file_counts.version_bytes + excluded.version_bytes;
    RETURN NULL;
END
$$;

CREATE FUNCTION public.versions_counted_out() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    UPDATE file_counts f SET version_bytes = f.version_bytes - c.total
    FROM (SELECT owner_id, sum(size) AS total FROM removed GROUP BY owner_id) c WHERE f.owner_id = c.owner_id;
    RETURN NULL;
END
$$;

CREATE FUNCTION public.versions_set_owner() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    NEW.owner_id := (SELECT owner_id FROM nodes WHERE id = NEW.node_id);
    RETURN NEW;
END
$$;

CREATE TEXT SEARCH CONFIGURATION public.search_english (
    PARSER = pg_catalog."default" );

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR asciiword WITH english_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR word WITH public.unaccent, english_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR numword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR email WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR url WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR host WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR sfloat WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR version WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR hword_numpart WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR hword_part WITH public.unaccent, english_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR hword_asciipart WITH english_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR numhword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR asciihword WITH english_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR hword WITH public.unaccent, english_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR url_path WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR file WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR "float" WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR "int" WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_english
    ADD MAPPING FOR uint WITH simple;

CREATE TEXT SEARCH CONFIGURATION public.search_german (
    PARSER = pg_catalog."default" );

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR asciiword WITH german_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR word WITH public.unaccent, german_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR numword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR email WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR url WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR host WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR sfloat WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR version WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR hword_numpart WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR hword_part WITH public.unaccent, german_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR hword_asciipart WITH german_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR numhword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR asciihword WITH german_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR hword WITH public.unaccent, german_stem;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR url_path WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR file WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR "float" WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR "int" WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_german
    ADD MAPPING FOR uint WITH simple;

CREATE TEXT SEARCH CONFIGURATION public.search_simple (
    PARSER = pg_catalog."default" );

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR asciiword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR word WITH public.unaccent, simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR numword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR email WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR url WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR host WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR sfloat WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR version WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR hword_numpart WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR hword_part WITH public.unaccent, simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR hword_asciipart WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR numhword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR asciihword WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR hword WITH public.unaccent, simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR url_path WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR file WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR "float" WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR "int" WITH simple;

ALTER TEXT SEARCH CONFIGURATION public.search_simple
    ADD MAPPING FOR uint WITH simple;

CREATE TABLE public.agent_calls (
    id bigint NOT NULL,
    token_id bigint NOT NULL,
    user_id bigint NOT NULL,
    agent_name text NOT NULL,
    tool text NOT NULL,
    summary text NOT NULL,
    outcome text NOT NULL,
    created_at bigint NOT NULL
);

ALTER TABLE public.agent_calls ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.agent_calls_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.agent_token_apps (
    token_id bigint NOT NULL,
    plugin_id text NOT NULL,
    may_write boolean NOT NULL
);

CREATE TABLE public.agent_token_folders (
    token_id bigint NOT NULL,
    node_id bigint NOT NULL
);

CREATE TABLE public.agent_tokens (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    name text NOT NULL,
    token_hash bytea NOT NULL,
    scopes integer NOT NULL,
    created_at bigint NOT NULL,
    expires_at bigint NOT NULL,
    last_used_at bigint,
    revoked_at bigint,
    CONSTRAINT agent_tokens_scopes_check CHECK ((((scopes >= 1) AND (scopes <= 7)) AND ((scopes & 1) = 1)))
);

ALTER TABLE public.agent_tokens ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.agent_tokens_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.app_tokens (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    name text NOT NULL,
    token_hash bytea NOT NULL,
    created_at bigint NOT NULL,
    last_used_at bigint,
    last_ip text,
    plugin_id text
);

ALTER TABLE public.app_tokens ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.app_tokens_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.audit_events (
    id bigint NOT NULL,
    at bigint NOT NULL,
    actor_id bigint,
    actor_name text NOT NULL,
    action text NOT NULL,
    outcome text NOT NULL,
    object_type text NOT NULL,
    object_id text NOT NULL,
    object_label text NOT NULL,
    ip text NOT NULL,
    user_agent text NOT NULL,
    details jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT audit_events_outcome_check CHECK ((outcome = ANY (ARRAY['ok'::text, 'fail'::text])))
);

ALTER TABLE public.audit_events ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.audit_events_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.backup_runs (
    id bigint NOT NULL,
    finished_at bigint NOT NULL,
    blob_count bigint NOT NULL,
    blob_bytes bigint NOT NULL
);

ALTER TABLE public.backup_runs ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.backup_runs_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.dead_blobs (
    blob text NOT NULL,
    dead_since bigint NOT NULL
);

CREATE TABLE public.exposure_policies (
    target_kind text NOT NULL,
    target_id text NOT NULL,
    min_zone_id text NOT NULL,
    outside_ui text DEFAULT 'lock'::text NOT NULL,
    mask_metadata boolean DEFAULT false NOT NULL,
    allow_cross_zone_write_only boolean DEFAULT false NOT NULL,
    CONSTRAINT exposure_policies_outside_ui_check CHECK ((outside_ui = ANY (ARRAY['hide'::text, 'lock'::text]))),
    CONSTRAINT exposure_policies_target_kind_check CHECK ((target_kind = ANY (ARRAY['app'::text, 'plugin'::text])))
);

CREATE TABLE public.file_activity (
    id bigint NOT NULL,
    node_id bigint NOT NULL,
    actor_id bigint,
    kind text NOT NULL,
    detail text,
    created_at bigint NOT NULL,
    CONSTRAINT file_activity_detail_check CHECK (((detail IS NULL) OR (char_length(detail) <= 300))),
    CONSTRAINT file_activity_kind_check CHECK ((kind = ANY (ARRAY['created'::text, 'updated'::text, 'renamed'::text, 'moved'::text, 'trashed'::text, 'restored'::text, 'shared'::text, 'unshared'::text, 'commented'::text])))
);

ALTER TABLE public.file_activity ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.file_activity_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.file_comments (
    id bigint NOT NULL,
    node_id bigint NOT NULL,
    author_id bigint,
    body text NOT NULL,
    created_at bigint NOT NULL,
    CONSTRAINT file_comments_body_check CHECK (((char_length(body) >= 1) AND (char_length(body) <= 4000)))
);

ALTER TABLE public.file_comments ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.file_comments_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.file_counts (
    owner_id bigint NOT NULL,
    nodes bigint DEFAULT 0 NOT NULL,
    version_bytes bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.group_members (
    group_id bigint NOT NULL,
    user_id bigint NOT NULL
);

CREATE TABLE public.groups (
    id bigint NOT NULL,
    name text NOT NULL
);

ALTER TABLE public.groups ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.groups_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.iam_rules (
    id bigint NOT NULL,
    name text NOT NULL,
    description text DEFAULT ''::text NOT NULL,
    effect text NOT NULL,
    actions text[] NOT NULL,
    principal_kind text,
    principal_id bigint,
    scope_kind text,
    scope_id bigint,
    condition text DEFAULT 'always'::text NOT NULL,
    condition_role text,
    enabled boolean DEFAULT true NOT NULL,
    builtin_key text,
    created_by bigint,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    CONSTRAINT iam_rules_actions_check CHECK (((cardinality(actions) >= 1) AND (cardinality(actions) <= 32))),
    CONSTRAINT iam_rules_check CHECK (((principal_kind IS NULL) = (principal_id IS NULL))),
    CONSTRAINT iam_rules_check1 CHECK (((condition = 'role_below'::text) = (condition_role IS NOT NULL))),
    CONSTRAINT iam_rules_condition_check CHECK ((condition = ANY (ARRAY['always'::text, 'role_below'::text]))),
    CONSTRAINT iam_rules_effect_check CHECK ((effect = ANY (ARRAY['allow'::text, 'deny'::text]))),
    CONSTRAINT iam_rules_principal_kind_check CHECK ((principal_kind = ANY (ARRAY['user'::text, 'group'::text])))
);

ALTER TABLE public.iam_rules ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.iam_rules_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.identities (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    provider_id bigint,
    issuer text NOT NULL,
    subject text NOT NULL,
    email text,
    created_at bigint NOT NULL,
    last_login_at bigint
);

ALTER TABLE public.identities ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.identities_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.instance_logo (
    id smallint NOT NULL,
    mime text NOT NULL,
    bytes bytea NOT NULL,
    updated_at bigint NOT NULL,
    CONSTRAINT instance_logo_id_check CHECK ((id = 1)),
    CONSTRAINT instance_logo_mime_check CHECK ((mime = ANY (ARRAY['image/png'::text, 'image/jpeg'::text, 'image/webp'::text])))
);

CREATE TABLE public.known_devices (
    user_id bigint NOT NULL,
    fingerprint bytea NOT NULL,
    first_seen_at bigint NOT NULL
);

CREATE UNLOGGED TABLE public.login_attempts (
    key text NOT NULL,
    attempts integer NOT NULL,
    started bigint NOT NULL
);

CREATE TABLE public.login_flows (
    poll_hash bytea NOT NULL,
    login_hash bytea NOT NULL,
    user_id bigint,
    client_name text NOT NULL,
    expires_at bigint NOT NULL
);

CREATE TABLE public.login_sessions (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    token_hash bytea NOT NULL,
    method text NOT NULL,
    ip text NOT NULL,
    user_agent text NOT NULL,
    created_at bigint NOT NULL,
    last_seen_at bigint NOT NULL,
    provider_id bigint,
    issuer text,
    subject text,
    provider_sid text,
    id_token_sealed text
);

ALTER TABLE public.login_sessions ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.login_sessions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.network_zones (
    id text NOT NULL,
    label text NOT NULL,
    rank integer NOT NULL,
    cidrs text[] DEFAULT '{}'::text[] NOT NULL,
    proxy_header_value text DEFAULT ''::text NOT NULL,
    created_at bigint NOT NULL
);

CREATE TABLE public.node_locks (
    id bigint NOT NULL,
    node_id bigint NOT NULL,
    owner_id bigint NOT NULL,
    token text NOT NULL,
    is_exclusive boolean NOT NULL,
    is_infinite boolean NOT NULL,
    owner_info text DEFAULT ''::text NOT NULL,
    timeout bigint NOT NULL,
    created_at bigint NOT NULL,
    expires_at bigint NOT NULL,
    CONSTRAINT node_locks_timeout_check CHECK ((timeout > 0))
);

ALTER TABLE public.node_locks ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.node_locks_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.node_previews (
    node_id bigint NOT NULL,
    version text NOT NULL,
    small bytea NOT NULL,
    large bytea NOT NULL
);

CREATE TABLE public.node_properties (
    user_id bigint NOT NULL,
    node_id bigint NOT NULL,
    namespace text NOT NULL,
    name text NOT NULL,
    value text NOT NULL
);

CREATE TABLE public.nodes (
    id bigint NOT NULL,
    owner_id bigint NOT NULL,
    parent_id bigint,
    name text NOT NULL COLLATE pg_catalog."C",
    is_dir boolean NOT NULL,
    size bigint DEFAULT 0 NOT NULL,
    mime text NOT NULL,
    blob text,
    etag text NOT NULL,
    mtime bigint NOT NULL,
    created_at bigint NOT NULL,
    trashed_at bigint,
    checksum text,
    modified_by bigint,
    draft_by bigint,
    draft_at bigint,
    CONSTRAINT nodes_check CHECK ((is_dir = (blob IS NULL))),
    CONSTRAINT nodes_check1 CHECK (((checksum IS NULL) OR ((blob IS NOT NULL) AND (length(checksum) <= 160))))
)
WITH (fillfactor='85');

ALTER TABLE public.nodes ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.nodes_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.notices (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    kind text NOT NULL,
    message text NOT NULL,
    created_at bigint NOT NULL,
    read_at bigint
);

ALTER TABLE public.notices ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.notices_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.notification_preferences (
    user_id bigint NOT NULL,
    app text NOT NULL,
    enabled boolean NOT NULL
);

CREATE TABLE public.oidc_providers (
    id bigint NOT NULL,
    slug text NOT NULL,
    label text NOT NULL,
    issuer text NOT NULL,
    client_id text NOT NULL,
    client_secret_sealed text,
    scopes text DEFAULT 'openid profile email'::text NOT NULL,
    is_enabled boolean DEFAULT true NOT NULL,
    auto_create boolean DEFAULT false NOT NULL,
    link_by_verified_email boolean DEFAULT false NOT NULL,
    allowed_domains text[] DEFAULT '{}'::text[] NOT NULL,
    allowed_groups text[] DEFAULT '{}'::text[] NOT NULL,
    claim_username text DEFAULT 'preferred_username'::text NOT NULL,
    claim_display_name text DEFAULT 'name'::text NOT NULL,
    claim_email text DEFAULT 'email'::text NOT NULL,
    claim_quota text,
    claim_groups text,
    claim_admin text,
    admin_values text[] DEFAULT '{}'::text[] NOT NULL,
    sync_groups boolean DEFAULT false NOT NULL,
    created_at bigint NOT NULL,
    provider_handles_second_factor boolean DEFAULT false NOT NULL,
    CONSTRAINT oidc_providers_label_check CHECK (((char_length(label) >= 1) AND (char_length(label) <= 60))),
    CONSTRAINT oidc_providers_slug_check CHECK ((slug ~ '^[a-z0-9][a-z0-9-]{0,39}$'::text))
);

ALTER TABLE public.oidc_providers ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.oidc_providers_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.outgoing_messages (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    plugin_id text NOT NULL,
    key text NOT NULL,
    subject text NOT NULL,
    recipients text[] NOT NULL,
    statuses text[] NOT NULL,
    details text[] NOT NULL,
    content bytea,
    send_at bigint NOT NULL,
    state text DEFAULT 'waiting'::text NOT NULL,
    error text DEFAULT ''::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    claimed_until bigint DEFAULT 0 NOT NULL,
    created_at bigint NOT NULL,
    CONSTRAINT outgoing_messages_key_check CHECK (((length(key) >= 1) AND (length(key) <= 128))),
    CONSTRAINT outgoing_messages_state_check CHECK ((state = ANY (ARRAY['waiting'::text, 'sending'::text, 'sent'::text, 'failed'::text])))
);

ALTER TABLE public.outgoing_messages ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.outgoing_messages_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.passkeys (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    credential_id bytea NOT NULL,
    name text NOT NULL,
    credential text NOT NULL,
    created_at bigint NOT NULL,
    last_used_at bigint
);

ALTER TABLE public.passkeys ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.passkeys_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.plugin_artwork (
    owner text NOT NULL,
    app text NOT NULL,
    path text NOT NULL,
    sha256 text NOT NULL,
    blob_hash text NOT NULL,
    media_type text NOT NULL,
    size bigint NOT NULL,
    CONSTRAINT plugin_artwork_app_check CHECK (((length(app) >= 1) AND (length(app) <= 128))),
    CONSTRAINT plugin_artwork_blob_hash_check CHECK ((blob_hash ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT plugin_artwork_owner_check CHECK (((length(owner) >= 1) AND (length(owner) <= 160))),
    CONSTRAINT plugin_artwork_path_check CHECK (((length(path) >= 1) AND (length(path) <= 512))),
    CONSTRAINT plugin_artwork_sha256_check CHECK ((sha256 ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT plugin_artwork_size_check CHECK ((size >= 0))
);

CREATE TABLE public.plugin_blobs (
    id text NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    blob text NOT NULL,
    name text NOT NULL,
    media_type text NOT NULL,
    size bigint NOT NULL,
    is_kept boolean DEFAULT false NOT NULL,
    created_at bigint NOT NULL,
    uploaded_by bigint,
    is_borrowed boolean DEFAULT false NOT NULL,
    is_used boolean DEFAULT false NOT NULL,
    CONSTRAINT plugin_blobs_blob_check CHECK ((blob ~ '^[0-9a-f]{64}$'::text))
);

CREATE TABLE public.plugin_claims (
    plugin_id text NOT NULL,
    kind text NOT NULL,
    value text NOT NULL,
    CONSTRAINT plugin_claims_kind_check CHECK ((kind = ANY (ARRAY['path'::text, 'property'::text])))
);

CREATE TABLE public.plugin_component_approvals (
    scope text NOT NULL,
    consumer text NOT NULL,
    consumer_digest text NOT NULL,
    interface_id text NOT NULL,
    provider text NOT NULL,
    provider_digest text NOT NULL,
    serial bigint NOT NULL,
    CONSTRAINT plugin_component_approvals_check CHECK ((consumer <> provider))
);

CREATE TABLE public.plugin_component_artifacts (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    version text NOT NULL,
    blob_hash text NOT NULL,
    authority text NOT NULL,
    manifest_json jsonb NOT NULL,
    CONSTRAINT plugin_component_artifacts_blob_hash_check CHECK ((blob_hash ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT plugin_component_artifacts_digest_check CHECK ((digest ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT plugin_component_artifacts_manifest_json_check CHECK ((jsonb_typeof(manifest_json) = 'object'::text)),
    CONSTRAINT plugin_component_artifacts_version_check CHECK (((length(version) >= 1) AND (length(version) <= 32)))
);

CREATE TABLE public.plugin_component_assets (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    variant text NOT NULL,
    path text NOT NULL,
    media_type text NOT NULL,
    blob_hash text NOT NULL,
    size bigint NOT NULL,
    br_blob_hash text,
    br_size bigint,
    CONSTRAINT plugin_component_assets_check CHECK (((br_blob_hash IS NULL) = (br_size IS NULL))),
    CONSTRAINT plugin_component_assets_size_check CHECK ((size >= 0)),
    CONSTRAINT plugin_component_assets_variant_check CHECK ((variant = ANY (ARRAY['sealed'::text, 'open'::text])))
);

CREATE TABLE public.plugin_component_authorities (
    id text NOT NULL,
    trusted boolean DEFAULT false NOT NULL,
    generation bigint DEFAULT 0 NOT NULL,
    CONSTRAINT plugin_component_authorities_id_check CHECK (((length(id) >= 1) AND (length(id) <= 160)))
);

CREATE TABLE public.plugin_component_denials (
    scope text NOT NULL,
    consumer text NOT NULL,
    interface_id text NOT NULL,
    noted_at bigint NOT NULL
);

CREATE TABLE public.plugin_component_earlier_editions (
    scope text NOT NULL,
    plugin_id text NOT NULL,
    digest text NOT NULL,
    replaced_by bigint NOT NULL,
    replaced_at bigint NOT NULL,
    plugin_epoch bigint NOT NULL,
    authority_epoch bigint NOT NULL
);

CREATE TABLE public.plugin_component_edges (
    scope text NOT NULL,
    generation bigint NOT NULL,
    consumer text NOT NULL,
    interface_id text NOT NULL,
    provider text NOT NULL,
    provider_export text NOT NULL,
    required boolean NOT NULL,
    approval_serial bigint NOT NULL
);

CREATE TABLE public.plugin_component_exports (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    interface_id text NOT NULL,
    CONSTRAINT plugin_component_exports_interface_id_check CHECK (((length(interface_id) >= 1) AND (length(interface_id) <= 180)))
);

CREATE TABLE public.plugin_component_generations (
    scope text NOT NULL,
    generation bigint NOT NULL,
    rollback_of bigint,
    created_at bigint NOT NULL,
    created_by bigint,
    CONSTRAINT plugin_component_generations_generation_check CHECK ((generation > 0))
);

CREATE TABLE public.plugin_component_grants (
    scope text NOT NULL,
    plugin_id text NOT NULL,
    capability text NOT NULL,
    resource text NOT NULL,
    granted_by bigint,
    granted_at bigint NOT NULL,
    CONSTRAINT plugin_component_grants_capability_check CHECK (((length(capability) >= 1) AND (length(capability) <= 160))),
    CONSTRAINT plugin_component_grants_resource_check CHECK ((length(resource) <= 512))
);

CREATE TABLE public.plugin_component_imports (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    interface_id text NOT NULL,
    required boolean NOT NULL,
    CONSTRAINT plugin_component_imports_interface_id_check CHECK (((length(interface_id) >= 1) AND (length(interface_id) <= 180)))
);

CREATE TABLE public.plugin_component_members (
    scope text NOT NULL,
    generation bigint NOT NULL,
    plugin_id text NOT NULL,
    digest text NOT NULL,
    "position" integer NOT NULL,
    plugin_epoch bigint NOT NULL,
    authority_epoch bigint NOT NULL
);

CREATE TABLE public.plugins (
    id text NOT NULL,
    version text NOT NULL,
    source_registry_id text,
    runtime text NOT NULL,
    manifest_json jsonb NOT NULL,
    package_blob_hash text DEFAULT ''::text NOT NULL,
    package_sha256 text DEFAULT ''::text NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    status text DEFAULT 'active'::text NOT NULL,
    last_error text,
    installed_by bigint,
    installed_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    component_generation bigint DEFAULT 0 NOT NULL,
    CONSTRAINT plugins_runtime_check CHECK ((runtime = ANY (ARRAY['builtin'::text, 'component'::text]))),
    CONSTRAINT plugins_status_check CHECK ((status = ANY (ARRAY['active'::text, 'disabled'::text, 'error'::text])))
);

CREATE VIEW public.plugin_component_live_members AS
 SELECT m.scope,
    m.generation,
    m.plugin_id,
    m.digest,
    a.blob_hash,
    a.manifest_json
   FROM (((public.plugin_component_members m
     JOIN public.plugins p ON ((p.id = m.plugin_id)))
     JOIN public.plugin_component_artifacts a ON (((a.plugin_id = m.plugin_id) AND (a.digest = m.digest))))
     JOIN public.plugin_component_authorities t ON ((t.id = a.authority)))
  WHERE ((p.runtime = 'component'::text) AND p.enabled AND (p.status = 'active'::text) AND (p.component_generation = m.plugin_epoch) AND t.trusted AND (t.generation = m.authority_epoch));

CREATE TABLE public.plugin_component_revoked_edges (
    scope text NOT NULL,
    generation bigint NOT NULL,
    consumer text NOT NULL,
    interface_id text NOT NULL
);

CREATE VIEW public.plugin_component_live_connections AS
 SELECT e.scope,
    e.generation,
    e.consumer,
    e.interface_id,
    pm.plugin_id AS provider,
    pm.digest AS provider_digest,
    pm.blob_hash AS provider_blob_hash,
    e.provider_export
   FROM (((public.plugin_component_edges e
     JOIN public.plugin_component_live_members cm ON (((cm.scope = e.scope) AND (cm.generation = e.generation) AND (cm.plugin_id = e.consumer))))
     JOIN public.plugin_component_live_members pm ON (((pm.scope = e.scope) AND (pm.generation = e.generation) AND (pm.plugin_id = e.provider))))
     JOIN public.plugin_component_approvals a ON ((((a.scope = e.scope) AND (a.consumer = e.consumer) AND (a.consumer_digest = cm.digest) AND (a.interface_id = e.interface_id) AND (a.provider = e.provider) AND (a.provider_digest = pm.digest)) AND (a.serial = e.approval_serial))))
  WHERE (NOT (EXISTS ( SELECT 1
           FROM public.plugin_component_revoked_edges r
          WHERE ((r.scope = e.scope) AND (r.generation = e.generation) AND (r.consumer = e.consumer) AND (r.interface_id = e.interface_id)))));

CREATE TABLE public.plugin_component_migrations (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    number bigint NOT NULL,
    name text NOT NULL,
    statements text NOT NULL,
    CONSTRAINT plugin_component_migrations_name_check CHECK (((length(name) >= 1) AND (length(name) <= 160))),
    CONSTRAINT plugin_component_migrations_number_check CHECK ((number > 0))
);

CREATE TABLE public.plugin_component_pages (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    manifest_json jsonb NOT NULL,
    bundle bytea NOT NULL,
    bundle_digest text NOT NULL,
    assets_digest text,
    CONSTRAINT plugin_component_pages_assets_digest_check CHECK ((assets_digest ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT plugin_component_pages_bundle_check CHECK ((octet_length(bundle) <= 4194304)),
    CONSTRAINT plugin_component_pages_bundle_digest_check CHECK ((bundle_digest ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT plugin_component_pages_manifest_json_check CHECK ((jsonb_typeof(manifest_json) = 'object'::text))
);

CREATE TABLE public.plugin_component_publishers (
    plugin_id text NOT NULL,
    authority text NOT NULL
);

CREATE TABLE public.plugin_component_scopes (
    scope text NOT NULL,
    revision bigint DEFAULT 0 NOT NULL,
    active_generation bigint DEFAULT 0 NOT NULL,
    approval_serial bigint DEFAULT 0 NOT NULL,
    CONSTRAINT plugin_component_scopes_scope_check CHECK ((scope ~ '^[a-z0-9_-]{1,64}$'::text))
);

CREATE VIEW public.plugin_component_reachable_editions AS
 SELECT e.scope,
    e.plugin_id,
    e.digest,
    e.replaced_at,
    a.manifest_json
   FROM (((((public.plugin_component_earlier_editions e
     JOIN public.plugin_component_scopes s ON ((s.scope = e.scope)))
     JOIN public.plugin_component_live_members m ON (((m.scope = e.scope) AND (m.generation = s.active_generation) AND (m.plugin_id = e.plugin_id))))
     JOIN public.plugins p ON ((p.id = e.plugin_id)))
     JOIN public.plugin_component_artifacts a ON (((a.plugin_id = e.plugin_id) AND (a.digest = e.digest))))
     JOIN public.plugin_component_authorities t ON ((t.id = a.authority)))
  WHERE ((p.component_generation = e.plugin_epoch) AND t.trusted AND (t.generation = e.authority_epoch));

CREATE TABLE public.plugin_component_refusals (
    scope text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    subject text NOT NULL,
    object text NOT NULL,
    CONSTRAINT plugin_component_refusals_kind_check CHECK ((kind = ANY (ARRAY['permission'::text, 'connection'::text, 'event'::text])))
);

CREATE TABLE public.plugin_component_settings (
    scope text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    value jsonb NOT NULL,
    updated_by bigint,
    updated_at bigint NOT NULL,
    CONSTRAINT plugin_component_settings_name_check CHECK ((name ~ '^[a-z0-9._-]{1,64}$'::text))
);

CREATE TABLE public.plugin_component_subscriptions (
    scope text NOT NULL,
    consumer text NOT NULL,
    consumer_digest text NOT NULL,
    source text NOT NULL,
    name text NOT NULL
);

CREATE TABLE public.plugin_data_owners (
    plugin_id text NOT NULL,
    authority text NOT NULL,
    name text NOT NULL,
    removed_at bigint
);

CREATE TABLE public.plugin_file_grants (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    node_id bigint NOT NULL,
    person_id bigint NOT NULL,
    can_write boolean NOT NULL,
    given_at bigint NOT NULL,
    by_opening boolean DEFAULT false NOT NULL
);

CREATE TABLE public.plugin_file_seen (
    scope text NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    root_id bigint NOT NULL,
    node_id bigint NOT NULL,
    parent_id bigint,
    name text NOT NULL,
    is_dir boolean NOT NULL,
    etag text NOT NULL,
    is_gone boolean DEFAULT false NOT NULL,
    checked_at bigint DEFAULT 0 NOT NULL,
    is_walked boolean DEFAULT true NOT NULL,
    not_before bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.plugin_job_schedules (
    scope text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    schedule text NOT NULL,
    next_at bigint NOT NULL
);

CREATE TABLE public.plugin_keys (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    sealed text NOT NULL,
    public text NOT NULL,
    created_at bigint NOT NULL
);

CREATE TABLE public.plugin_live_documents (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    version bigint DEFAULT 0 NOT NULL,
    snapshot text,
    snapshot_version bigint DEFAULT 0 NOT NULL,
    snapshot_by bigint,
    previous text,
    previous_version bigint,
    previous_by bigint,
    previous_until bigint,
    bytes bigint DEFAULT 0 NOT NULL,
    log_ops bigint DEFAULT 0 NOT NULL,
    log_bytes bigint DEFAULT 0 NOT NULL,
    op_bytes bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.plugin_live_guards (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    needs jsonb NOT NULL
);

CREATE UNLOGGED TABLE public.plugin_live_members (
    member text NOT NULL,
    stream text NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    person bigint NOT NULL,
    digest text NOT NULL,
    state text,
    seen_at bigint NOT NULL
);

CREATE TABLE public.plugin_live_ops (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    seq bigint NOT NULL,
    person bigint NOT NULL,
    batch text NOT NULL,
    data text NOT NULL
);

CREATE TABLE public.plugin_open_defaults (
    tenant text NOT NULL,
    person_id bigint,
    extension text NOT NULL,
    plugin_id text NOT NULL
);

CREATE TABLE public.plugin_registries (
    id text NOT NULL,
    name text NOT NULL,
    url text NOT NULL,
    public_key_ed25519 text NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    etag text DEFAULT ''::text NOT NULL,
    cached_index_json jsonb DEFAULT '[]'::jsonb NOT NULL,
    synced_at bigint,
    sync_error text DEFAULT ''::text NOT NULL
);

CREATE TABLE public.plugin_resource_shares (
    id bigint NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    user_id bigint,
    group_id bigint,
    actions text[] NOT NULL,
    created_by bigint,
    created_at bigint NOT NULL,
    everyone boolean DEFAULT false NOT NULL,
    CONSTRAINT plugin_resource_shares_actions_check CHECK (((cardinality(actions) >= 1) AND (cardinality(actions) <= 16))),
    CONSTRAINT plugin_resource_shares_kind_check CHECK ((kind ~ '^[a-z0-9._-]{1,64}$'::text)),
    CONSTRAINT plugin_resource_shares_one_grantee CHECK ((num_nonnulls(user_id, group_id) =
CASE
    WHEN everyone THEN 0
    ELSE 1
END)),
    CONSTRAINT plugin_resource_shares_resource_id_check CHECK (((length(resource_id) >= 1) AND (length(resource_id) <= 200)))
);

ALTER TABLE public.plugin_resource_shares ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.plugin_resource_shares_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.plugin_resources (
    number bigint NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    owner_id bigint,
    shared boolean DEFAULT false NOT NULL,
    created_at bigint NOT NULL,
    CONSTRAINT plugin_resources_check CHECK (((NOT shared) OR (owner_id IS NULL))),
    CONSTRAINT plugin_resources_kind_check CHECK ((kind ~ '^[a-z0-9._-]{1,64}$'::text)),
    CONSTRAINT plugin_resources_resource_id_check CHECK (((length(resource_id) >= 1) AND (length(resource_id) <= 200)))
);

ALTER TABLE public.plugin_resources ALTER COLUMN number ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.plugin_resources_number_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.plugin_rights_nodes (
    node text NOT NULL,
    revision bigint NOT NULL,
    CONSTRAINT plugin_rights_nodes_node_check CHECK (((length(node) >= 1) AND (length(node) <= 64)))
);

CREATE TABLE public.plugin_rights_revision (
    id boolean DEFAULT true NOT NULL,
    revision bigint NOT NULL,
    CONSTRAINT plugin_rights_revision_id_check CHECK (id)
);

CREATE TABLE public.plugin_search_entries (
    id bigint NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    entry_id text NOT NULL,
    about jsonb NOT NULL
);

ALTER TABLE public.plugin_search_entries ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.plugin_search_entries_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.plugin_secrets (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    sealed text NOT NULL,
    host text NOT NULL,
    updated_at bigint NOT NULL
);

CREATE TABLE public.plugin_servers (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    need text NOT NULL,
    host text NOT NULL,
    port integer NOT NULL,
    in_network boolean NOT NULL,
    ca text,
    created_at bigint NOT NULL,
    CONSTRAINT plugin_servers_port_check CHECK (((port >= 1) AND (port <= 65535)))
);

CREATE TABLE public.plugin_sql_logins (
    plugin_id text NOT NULL,
    tenant text NOT NULL,
    role_name text NOT NULL,
    sealed_password text NOT NULL,
    created_at bigint NOT NULL,
    CONSTRAINT plugin_sql_logins_tenant_check CHECK (((length(tenant) >= 1) AND (length(tenant) <= 160)))
);

CREATE TABLE public.plugin_sql_migrations (
    plugin_id text NOT NULL,
    number bigint NOT NULL,
    name text NOT NULL,
    statements text NOT NULL,
    checksum text NOT NULL,
    compatible_from bigint NOT NULL,
    applied_at bigint NOT NULL,
    CONSTRAINT plugin_sql_migrations_compatible_from_check CHECK ((compatible_from >= 0)),
    CONSTRAINT plugin_sql_migrations_name_check CHECK (((length(name) >= 1) AND (length(name) <= 160))),
    CONSTRAINT plugin_sql_migrations_number_check CHECK ((number > 0))
);

CREATE TABLE public.plugin_sql_schemas (
    plugin_id text NOT NULL,
    authority text NOT NULL,
    schema_name text NOT NULL,
    owner_role text NOT NULL,
    migrator_role text NOT NULL,
    created_at bigint NOT NULL
);

CREATE TABLE public.plugin_webhook_repeats (
    key_hash text NOT NULL,
    body_hash text NOT NULL,
    at bigint NOT NULL
);

CREATE TABLE public.plugin_webhooks (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    name text NOT NULL,
    about text NOT NULL,
    key_hash text NOT NULL,
    sealed text NOT NULL,
    created_at bigint NOT NULL
);

CREATE TABLE public.plugin_work (
    id bigint NOT NULL,
    scope text NOT NULL,
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    name text NOT NULL,
    job_key text,
    payload jsonb NOT NULL,
    run_at bigint NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    claimed_until bigint,
    failed_at bigint,
    error text,
    created_at bigint NOT NULL,
    CONSTRAINT plugin_work_error_check CHECK ((length(error) <= 2000)),
    CONSTRAINT plugin_work_job_key_check CHECK ((length(job_key) <= 200)),
    CONSTRAINT plugin_work_kind_check CHECK ((kind = ANY (ARRAY['published'::text, 'event'::text, 'job'::text, 'search'::text, 'source'::text, 'webhook'::text]))),
    CONSTRAINT plugin_work_name_check CHECK ((name ~ '^[a-z0-9._-]{1,64}$'::text))
);

ALTER TABLE public.plugin_work ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.plugin_work_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.recovery_codes (
    user_id bigint NOT NULL,
    code_hash bytea NOT NULL,
    used_at bigint
);

CREATE TABLE public.search_chunk (
    id bigint NOT NULL,
    doc_id bigint NOT NULL,
    kind smallint NOT NULL,
    seq integer NOT NULL,
    lang text NOT NULL,
    body text NOT NULL,
    tsv tsvector NOT NULL,
    locators bigint[] NOT NULL,
    hash text NOT NULL
);

ALTER TABLE public.search_chunk ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.search_chunk_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.search_doc (
    id bigint NOT NULL,
    kind smallint NOT NULL,
    ref_id bigint NOT NULL,
    title text NOT NULL,
    path text DEFAULT ''::text NOT NULL,
    author_id bigint,
    modified_at bigint NOT NULL,
    locators bigint[] NOT NULL,
    lang text DEFAULT 'simple'::text NOT NULL,
    title_tsv tsvector NOT NULL,
    content_key text,
    indexed_at bigint NOT NULL
);

ALTER TABLE public.search_doc ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.search_doc_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.search_embedding_cache (
    model text NOT NULL,
    hash text NOT NULL,
    dims integer NOT NULL,
    vec bytea NOT NULL,
    created_at bigint NOT NULL
);

CREATE TABLE public.search_extract_cache (
    blob text NOT NULL,
    body text NOT NULL,
    extracted_at bigint NOT NULL
);

CREATE TABLE public.search_outbox (
    id bigint NOT NULL,
    kind smallint NOT NULL,
    ref_id bigint NOT NULL,
    op smallint NOT NULL,
    lane smallint NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    run_after bigint NOT NULL,
    claimed_by text,
    claimed_at bigint,
    last_error text,
    created_at bigint NOT NULL
);

ALTER TABLE public.search_outbox ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.search_outbox_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.settings (
    key text NOT NULL,
    value text NOT NULL
);

CREATE TABLE public.shares (
    id bigint NOT NULL,
    node_id bigint NOT NULL,
    sharer_id bigint NOT NULL,
    user_id bigint,
    group_id bigint,
    token text,
    password text,
    permissions integer NOT NULL,
    expires_at bigint,
    created_at bigint NOT NULL,
    CONSTRAINT shares_check CHECK ((num_nonnulls(user_id, group_id, token) = 1)),
    CONSTRAINT shares_permissions CHECK ((((permissions >= 1) AND (permissions <= 31)) AND ((permissions & 1) = 1)))
);

ALTER TABLE public.shares ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.shares_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.sign_in_steps (
    token_hash bytea NOT NULL,
    kind text NOT NULL,
    user_id bigint,
    content jsonb NOT NULL,
    expires_at bigint NOT NULL
);

CREATE TABLE public.sso_memberships (
    user_id bigint NOT NULL,
    group_id bigint NOT NULL
);

CREATE TABLE public.stars (
    user_id bigint NOT NULL,
    node_id bigint NOT NULL
);

CREATE TABLE public.suite_notifications (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    app text NOT NULL,
    kind text NOT NULL,
    title text NOT NULL,
    details jsonb DEFAULT '{}'::jsonb NOT NULL,
    href text,
    created_at bigint NOT NULL,
    read_at bigint,
    plugin_tenant text,
    plugin_about jsonb,
    plugin_key text,
    titles jsonb,
    CONSTRAINT suite_notifications_app_check CHECK ((app ~ '^[a-z0-9-]{2,64}$'::text)),
    CONSTRAINT suite_notifications_href_check CHECK (((href IS NULL) OR ((href ~~ '/%'::text) AND (href !~~ '//%'::text) AND (char_length(href) <= 500)))),
    CONSTRAINT suite_notifications_kind_check CHECK (((char_length(kind) >= 1) AND (char_length(kind) <= 64))),
    CONSTRAINT suite_notifications_title_check CHECK ((char_length(title) <= 300))
);

CREATE SEQUENCE public.suite_notifications_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

ALTER SEQUENCE public.suite_notifications_id_seq OWNED BY public.suite_notifications.id;

CREATE TABLE public.team_folder_groups (
    team_id bigint NOT NULL,
    group_id bigint NOT NULL,
    permissions integer NOT NULL,
    CONSTRAINT team_folder_groups_permissions_check CHECK ((((permissions >= 1) AND (permissions <= 31)) AND ((permissions & 1) = 1)))
);

CREATE TABLE public.team_folders (
    id bigint NOT NULL,
    account_id bigint NOT NULL,
    node_id bigint NOT NULL,
    name text NOT NULL,
    created_at bigint NOT NULL,
    deleted_at bigint
);

ALTER TABLE public.team_folders ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.team_folders_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.upload_reservations (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    upload text NOT NULL,
    bytes bigint NOT NULL,
    renewed_at bigint NOT NULL,
    CONSTRAINT upload_reservations_bytes_check CHECK ((bytes >= 0))
);

ALTER TABLE public.upload_reservations ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.upload_reservations_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.user_avatars (
    user_id bigint NOT NULL,
    png bytea NOT NULL,
    updated_at bigint NOT NULL
);

CREATE TABLE public.user_invitations (
    id bigint NOT NULL,
    token_hash bytea NOT NULL,
    email text NOT NULL,
    display_name text DEFAULT ''::text NOT NULL,
    group_ids bigint[] DEFAULT '{}'::bigint[] NOT NULL,
    quota_bytes bigint,
    created_by bigint,
    created_at bigint NOT NULL,
    expires_at bigint NOT NULL,
    used_at bigint,
    revoked_at bigint,
    CONSTRAINT user_invitations_quota_bytes_check CHECK (((quota_bytes IS NULL) OR (quota_bytes >= 0)))
);

ALTER TABLE public.user_invitations ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.user_invitations_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.user_preferences (
    user_id bigint NOT NULL,
    key text NOT NULL,
    value text NOT NULL,
    CONSTRAINT user_preferences_key_check CHECK (((key = 'theme'::text) OR (key ~ '^notify\.[a-z]{2,24}$'::text))),
    CONSTRAINT user_preferences_value_check CHECK ((char_length(value) <= 32))
);

CREATE TABLE public.user_security (
    user_id bigint NOT NULL,
    totp_secret_sealed text,
    totp_confirmed_at bigint,
    totp_last_step bigint DEFAULT 0 NOT NULL,
    webauthn_handle uuid DEFAULT gen_random_uuid() NOT NULL,
    recovery_generated_at bigint
);

CREATE TABLE public.users (
    id bigint NOT NULL,
    username text NOT NULL,
    display_name text NOT NULL,
    email text,
    password text NOT NULL,
    remember_token text,
    is_admin boolean DEFAULT false NOT NULL,
    is_disabled boolean DEFAULT false NOT NULL,
    quota_bytes bigint,
    created_at bigint NOT NULL,
    max_nodes bigint,
    is_team boolean DEFAULT false NOT NULL,
    deleted_at bigint,
    start_page text DEFAULT 'home'::text NOT NULL,
    time_zone text DEFAULT ''::text NOT NULL,
    email_confirmed boolean DEFAULT false NOT NULL,
    language text DEFAULT ''::text NOT NULL,
    CONSTRAINT users_deleted_is_disabled CHECK (((deleted_at IS NULL) OR is_disabled)),
    CONSTRAINT users_email_not_blank CHECK (((email IS NULL) OR (email <> ''::text))),
    CONSTRAINT users_language_check CHECK ((length(language) <= 16)),
    CONSTRAINT users_max_nodes_check CHECK ((max_nodes >= 0)),
    CONSTRAINT users_quota_bytes_check CHECK ((quota_bytes >= 0)),
    CONSTRAINT users_start_page_check CHECK ((start_page = ANY (ARRAY['home'::text, 'files'::text]))),
    CONSTRAINT users_team_is_locked CHECK (((NOT is_team) OR (is_disabled AND (NOT is_admin)))),
    CONSTRAINT users_time_zone_check CHECK ((length(time_zone) <= 64))
);

ALTER TABLE public.users ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.users_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

CREATE TABLE public.versions (
    id bigint NOT NULL,
    node_id bigint NOT NULL,
    blob text NOT NULL,
    size bigint NOT NULL,
    mtime bigint NOT NULL,
    checksum text,
    owner_id bigint NOT NULL,
    CONSTRAINT versions_checksum_check CHECK (((checksum IS NULL) OR (length(checksum) <= 160)))
);

ALTER TABLE public.versions ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.versions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

ALTER TABLE ONLY public.suite_notifications ALTER COLUMN id SET DEFAULT nextval('public.suite_notifications_id_seq'::regclass);

ALTER TABLE ONLY public.agent_calls
    ADD CONSTRAINT agent_calls_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.agent_token_apps
    ADD CONSTRAINT agent_token_apps_pkey PRIMARY KEY (token_id, plugin_id);

ALTER TABLE ONLY public.agent_token_folders
    ADD CONSTRAINT agent_token_folders_pkey PRIMARY KEY (token_id, node_id);

ALTER TABLE ONLY public.agent_tokens
    ADD CONSTRAINT agent_tokens_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.agent_tokens
    ADD CONSTRAINT agent_tokens_token_hash_key UNIQUE (token_hash);

ALTER TABLE ONLY public.app_tokens
    ADD CONSTRAINT app_tokens_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.app_tokens
    ADD CONSTRAINT app_tokens_token_hash_key UNIQUE (token_hash);

ALTER TABLE ONLY public.audit_events
    ADD CONSTRAINT audit_events_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.backup_runs
    ADD CONSTRAINT backup_runs_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.dead_blobs
    ADD CONSTRAINT dead_blobs_pkey PRIMARY KEY (blob);

ALTER TABLE ONLY public.exposure_policies
    ADD CONSTRAINT exposure_policies_pkey PRIMARY KEY (target_kind, target_id);

ALTER TABLE ONLY public.file_activity
    ADD CONSTRAINT file_activity_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.file_comments
    ADD CONSTRAINT file_comments_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.file_counts
    ADD CONSTRAINT file_counts_pkey PRIMARY KEY (owner_id);

ALTER TABLE ONLY public.group_members
    ADD CONSTRAINT group_members_pkey PRIMARY KEY (group_id, user_id);

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT groups_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.iam_rules
    ADD CONSTRAINT iam_rules_builtin_key_key UNIQUE (builtin_key);

ALTER TABLE ONLY public.iam_rules
    ADD CONSTRAINT iam_rules_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.identities
    ADD CONSTRAINT identities_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.instance_logo
    ADD CONSTRAINT instance_logo_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.known_devices
    ADD CONSTRAINT known_devices_pkey PRIMARY KEY (user_id, fingerprint);

ALTER TABLE ONLY public.login_attempts
    ADD CONSTRAINT login_attempts_pkey PRIMARY KEY (key);

ALTER TABLE ONLY public.login_flows
    ADD CONSTRAINT login_flows_login_hash_key UNIQUE (login_hash);

ALTER TABLE ONLY public.login_flows
    ADD CONSTRAINT login_flows_pkey PRIMARY KEY (poll_hash);

ALTER TABLE ONLY public.login_sessions
    ADD CONSTRAINT login_sessions_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.login_sessions
    ADD CONSTRAINT login_sessions_token_hash_key UNIQUE (token_hash);

ALTER TABLE ONLY public.network_zones
    ADD CONSTRAINT network_zones_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.node_locks
    ADD CONSTRAINT node_locks_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.node_locks
    ADD CONSTRAINT node_locks_token_key UNIQUE (token);

ALTER TABLE ONLY public.node_previews
    ADD CONSTRAINT node_previews_pkey PRIMARY KEY (node_id);

ALTER TABLE ONLY public.node_properties
    ADD CONSTRAINT node_properties_pkey PRIMARY KEY (user_id, node_id, namespace, name);

ALTER TABLE ONLY public.nodes
    ADD CONSTRAINT nodes_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.notices
    ADD CONSTRAINT notices_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.notification_preferences
    ADD CONSTRAINT notification_preferences_pkey PRIMARY KEY (user_id, app);

ALTER TABLE ONLY public.oidc_providers
    ADD CONSTRAINT oidc_providers_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.outgoing_messages
    ADD CONSTRAINT outgoing_messages_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.outgoing_messages
    ADD CONSTRAINT outgoing_messages_user_id_plugin_id_key_key UNIQUE (user_id, plugin_id, key);

ALTER TABLE ONLY public.passkeys
    ADD CONSTRAINT passkeys_credential_id_key UNIQUE (credential_id);

ALTER TABLE ONLY public.passkeys
    ADD CONSTRAINT passkeys_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugin_artwork
    ADD CONSTRAINT plugin_artwork_pkey PRIMARY KEY (owner, app, path);

ALTER TABLE ONLY public.plugin_blobs
    ADD CONSTRAINT plugin_blobs_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugin_claims
    ADD CONSTRAINT plugin_claims_pkey PRIMARY KEY (kind, value);

ALTER TABLE ONLY public.plugin_component_approvals
    ADD CONSTRAINT plugin_component_approvals_pkey PRIMARY KEY (scope, consumer, consumer_digest, interface_id, provider, provider_digest);

ALTER TABLE ONLY public.plugin_component_artifacts
    ADD CONSTRAINT plugin_component_artifacts_pkey PRIMARY KEY (plugin_id, digest);

ALTER TABLE ONLY public.plugin_component_artifacts
    ADD CONSTRAINT plugin_component_artifacts_plugin_id_version_key UNIQUE (plugin_id, version);

ALTER TABLE ONLY public.plugin_component_assets
    ADD CONSTRAINT plugin_component_assets_pkey PRIMARY KEY (plugin_id, digest, variant, path);

ALTER TABLE ONLY public.plugin_component_authorities
    ADD CONSTRAINT plugin_component_authorities_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugin_component_denials
    ADD CONSTRAINT plugin_component_denials_pkey PRIMARY KEY (scope, consumer, interface_id);

ALTER TABLE ONLY public.plugin_component_earlier_editions
    ADD CONSTRAINT plugin_component_earlier_editions_pkey PRIMARY KEY (scope, plugin_id, digest);

ALTER TABLE ONLY public.plugin_component_edges
    ADD CONSTRAINT plugin_component_edges_pkey PRIMARY KEY (scope, generation, consumer, interface_id);

ALTER TABLE ONLY public.plugin_component_exports
    ADD CONSTRAINT plugin_component_exports_pkey PRIMARY KEY (plugin_id, digest, interface_id);

ALTER TABLE ONLY public.plugin_component_generations
    ADD CONSTRAINT plugin_component_generations_pkey PRIMARY KEY (scope, generation);

ALTER TABLE ONLY public.plugin_component_grants
    ADD CONSTRAINT plugin_component_grants_pkey PRIMARY KEY (scope, plugin_id, capability, resource);

ALTER TABLE ONLY public.plugin_component_imports
    ADD CONSTRAINT plugin_component_imports_pkey PRIMARY KEY (plugin_id, digest, interface_id);

ALTER TABLE ONLY public.plugin_component_members
    ADD CONSTRAINT plugin_component_members_pkey PRIMARY KEY (scope, generation, plugin_id);

ALTER TABLE ONLY public.plugin_component_migrations
    ADD CONSTRAINT plugin_component_migrations_pkey PRIMARY KEY (plugin_id, digest, number);

ALTER TABLE ONLY public.plugin_component_pages
    ADD CONSTRAINT plugin_component_pages_pkey PRIMARY KEY (plugin_id, digest);

ALTER TABLE ONLY public.plugin_component_publishers
    ADD CONSTRAINT plugin_component_publishers_pkey PRIMARY KEY (plugin_id);

ALTER TABLE ONLY public.plugin_component_publishers
    ADD CONSTRAINT plugin_component_publishers_plugin_id_authority_key UNIQUE (plugin_id, authority);

ALTER TABLE ONLY public.plugin_component_refusals
    ADD CONSTRAINT plugin_component_refusals_pkey PRIMARY KEY (scope, plugin_id, kind, subject, object);

ALTER TABLE ONLY public.plugin_component_revoked_edges
    ADD CONSTRAINT plugin_component_revoked_edges_pkey PRIMARY KEY (scope, generation, consumer, interface_id);

ALTER TABLE ONLY public.plugin_component_scopes
    ADD CONSTRAINT plugin_component_scopes_pkey PRIMARY KEY (scope);

ALTER TABLE ONLY public.plugin_component_settings
    ADD CONSTRAINT plugin_component_settings_pkey PRIMARY KEY (scope, plugin_id, name);

ALTER TABLE ONLY public.plugin_component_subscriptions
    ADD CONSTRAINT plugin_component_subscriptions_pkey PRIMARY KEY (scope, consumer, consumer_digest, source, name);

ALTER TABLE ONLY public.plugin_data_owners
    ADD CONSTRAINT plugin_data_owners_pkey PRIMARY KEY (plugin_id);

ALTER TABLE ONLY public.plugin_file_grants
    ADD CONSTRAINT plugin_file_grants_pkey PRIMARY KEY (tenant, plugin_id, person_id, node_id);

ALTER TABLE ONLY public.plugin_file_seen
    ADD CONSTRAINT plugin_file_seen_pkey PRIMARY KEY (scope, tenant, plugin_id, root_id, node_id);

ALTER TABLE ONLY public.plugin_job_schedules
    ADD CONSTRAINT plugin_job_schedules_pkey PRIMARY KEY (scope, plugin_id, name);

ALTER TABLE ONLY public.plugin_keys
    ADD CONSTRAINT plugin_keys_pkey PRIMARY KEY (tenant, plugin_id, name);

ALTER TABLE ONLY public.plugin_live_documents
    ADD CONSTRAINT plugin_live_documents_pkey PRIMARY KEY (tenant, plugin_id, kind, resource_id);

ALTER TABLE ONLY public.plugin_live_guards
    ADD CONSTRAINT plugin_live_guards_pkey PRIMARY KEY (tenant, plugin_id, kind, resource_id);

ALTER TABLE ONLY public.plugin_live_members
    ADD CONSTRAINT plugin_live_members_pkey PRIMARY KEY (member);

ALTER TABLE ONLY public.plugin_live_ops
    ADD CONSTRAINT plugin_live_ops_pkey PRIMARY KEY (tenant, plugin_id, kind, resource_id, seq);

ALTER TABLE ONLY public.plugin_open_defaults
    ADD CONSTRAINT plugin_open_defaults_tenant_person_id_extension_key UNIQUE NULLS NOT DISTINCT (tenant, person_id, extension);

ALTER TABLE ONLY public.plugin_registries
    ADD CONSTRAINT plugin_registries_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugin_resource_shares
    ADD CONSTRAINT plugin_resource_shares_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugin_resource_shares
    ADD CONSTRAINT plugin_resource_shares_tenant_plugin_id_kind_resource_id_us_key UNIQUE NULLS NOT DISTINCT (tenant, plugin_id, kind, resource_id, user_id, group_id);

ALTER TABLE ONLY public.plugin_resources
    ADD CONSTRAINT plugin_resources_number_key UNIQUE (number);

ALTER TABLE ONLY public.plugin_resources
    ADD CONSTRAINT plugin_resources_pkey PRIMARY KEY (tenant, plugin_id, kind, resource_id);

ALTER TABLE ONLY public.plugin_rights_nodes
    ADD CONSTRAINT plugin_rights_nodes_pkey PRIMARY KEY (node);

ALTER TABLE ONLY public.plugin_rights_revision
    ADD CONSTRAINT plugin_rights_revision_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugin_search_entries
    ADD CONSTRAINT plugin_search_entries_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugin_search_entries
    ADD CONSTRAINT plugin_search_entries_tenant_plugin_id_entry_id_key UNIQUE (tenant, plugin_id, entry_id);

ALTER TABLE ONLY public.plugin_secrets
    ADD CONSTRAINT plugin_secrets_pkey PRIMARY KEY (tenant, plugin_id, name);

ALTER TABLE ONLY public.plugin_servers
    ADD CONSTRAINT plugin_servers_pkey PRIMARY KEY (tenant, plugin_id, host, port);

ALTER TABLE ONLY public.plugin_sql_logins
    ADD CONSTRAINT plugin_sql_logins_pkey PRIMARY KEY (plugin_id, tenant);

ALTER TABLE ONLY public.plugin_sql_logins
    ADD CONSTRAINT plugin_sql_logins_role_name_key UNIQUE (role_name);

ALTER TABLE ONLY public.plugin_sql_migrations
    ADD CONSTRAINT plugin_sql_migrations_pkey PRIMARY KEY (plugin_id, number);

ALTER TABLE ONLY public.plugin_sql_schemas
    ADD CONSTRAINT plugin_sql_schemas_migrator_role_key UNIQUE (migrator_role);

ALTER TABLE ONLY public.plugin_sql_schemas
    ADD CONSTRAINT plugin_sql_schemas_owner_role_key UNIQUE (owner_role);

ALTER TABLE ONLY public.plugin_sql_schemas
    ADD CONSTRAINT plugin_sql_schemas_pkey PRIMARY KEY (plugin_id);

ALTER TABLE ONLY public.plugin_sql_schemas
    ADD CONSTRAINT plugin_sql_schemas_schema_name_key UNIQUE (schema_name);

ALTER TABLE ONLY public.plugin_webhook_repeats
    ADD CONSTRAINT plugin_webhook_repeats_pkey PRIMARY KEY (key_hash, body_hash);

ALTER TABLE ONLY public.plugin_webhooks
    ADD CONSTRAINT plugin_webhooks_key_hash_key UNIQUE (key_hash);

ALTER TABLE ONLY public.plugin_webhooks
    ADD CONSTRAINT plugin_webhooks_pkey PRIMARY KEY (tenant, plugin_id, name, about);

ALTER TABLE ONLY public.plugin_work
    ADD CONSTRAINT plugin_work_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.plugins
    ADD CONSTRAINT plugins_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.recovery_codes
    ADD CONSTRAINT recovery_codes_pkey PRIMARY KEY (user_id, code_hash);

ALTER TABLE ONLY public.search_chunk
    ADD CONSTRAINT search_chunk_doc_id_seq_key UNIQUE (doc_id, seq);

ALTER TABLE ONLY public.search_chunk
    ADD CONSTRAINT search_chunk_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.search_doc
    ADD CONSTRAINT search_doc_kind_ref_id_key UNIQUE (kind, ref_id);

ALTER TABLE ONLY public.search_doc
    ADD CONSTRAINT search_doc_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.search_embedding_cache
    ADD CONSTRAINT search_embedding_cache_pkey PRIMARY KEY (model, hash);

ALTER TABLE ONLY public.search_extract_cache
    ADD CONSTRAINT search_extract_cache_pkey PRIMARY KEY (blob);

ALTER TABLE ONLY public.search_outbox
    ADD CONSTRAINT search_outbox_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.settings
    ADD CONSTRAINT settings_pkey PRIMARY KEY (key);

ALTER TABLE ONLY public.shares
    ADD CONSTRAINT shares_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.shares
    ADD CONSTRAINT shares_token_key UNIQUE (token);

ALTER TABLE ONLY public.sign_in_steps
    ADD CONSTRAINT sign_in_steps_pkey PRIMARY KEY (token_hash);

ALTER TABLE ONLY public.sso_memberships
    ADD CONSTRAINT sso_memberships_pkey PRIMARY KEY (user_id, group_id);

ALTER TABLE ONLY public.stars
    ADD CONSTRAINT stars_pkey PRIMARY KEY (user_id, node_id);

ALTER TABLE ONLY public.suite_notifications
    ADD CONSTRAINT suite_notifications_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.team_folder_groups
    ADD CONSTRAINT team_folder_groups_pkey PRIMARY KEY (team_id, group_id);

ALTER TABLE ONLY public.team_folders
    ADD CONSTRAINT team_folders_account_id_key UNIQUE (account_id);

ALTER TABLE ONLY public.team_folders
    ADD CONSTRAINT team_folders_node_id_key UNIQUE (node_id);

ALTER TABLE ONLY public.team_folders
    ADD CONSTRAINT team_folders_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.upload_reservations
    ADD CONSTRAINT upload_reservations_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.user_avatars
    ADD CONSTRAINT user_avatars_pkey PRIMARY KEY (user_id);

ALTER TABLE ONLY public.user_invitations
    ADD CONSTRAINT user_invitations_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.user_invitations
    ADD CONSTRAINT user_invitations_token_hash_key UNIQUE (token_hash);

ALTER TABLE ONLY public.user_preferences
    ADD CONSTRAINT user_preferences_pkey PRIMARY KEY (user_id, key);

ALTER TABLE ONLY public.user_security
    ADD CONSTRAINT user_security_pkey PRIMARY KEY (user_id);

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.versions
    ADD CONSTRAINT versions_pkey PRIMARY KEY (id);

CREATE INDEX agent_calls_token_time ON public.agent_calls USING btree (token_id, created_at);

CREATE INDEX agent_calls_user_time ON public.agent_calls USING btree (user_id, id DESC);

CREATE INDEX agent_token_folders_node ON public.agent_token_folders USING btree (node_id);

CREATE INDEX agent_tokens_user ON public.agent_tokens USING btree (user_id);

CREATE INDEX app_tokens_plugin ON public.app_tokens USING btree (plugin_id) WHERE (plugin_id IS NOT NULL);

CREATE INDEX app_tokens_user ON public.app_tokens USING btree (user_id);

CREATE INDEX audit_events_action ON public.audit_events USING btree (action text_pattern_ops, id DESC);

CREATE INDEX audit_events_actor ON public.audit_events USING btree (actor_id, id DESC);

CREATE INDEX audit_events_at ON public.audit_events USING btree (at DESC, id DESC);

CREATE INDEX exposure_policies_min_zone_idx ON public.exposure_policies USING btree (min_zone_id);

CREATE INDEX file_activity_node ON public.file_activity USING btree (node_id, id DESC);

CREATE INDEX file_comments_node ON public.file_comments USING btree (node_id, id);

CREATE INDEX group_members_user ON public.group_members USING btree (user_id);

CREATE UNIQUE INDEX groups_name ON public.groups USING btree (lower(name));

CREATE INDEX iam_rules_enabled ON public.iam_rules USING btree (enabled, effect);

CREATE UNIQUE INDEX identities_subject ON public.identities USING btree (issuer, subject);

CREATE INDEX identities_user ON public.identities USING btree (user_id);

CREATE INDEX login_flows_expiry ON public.login_flows USING btree (expires_at);

CREATE INDEX login_sessions_provider ON public.login_sessions USING btree (issuer, subject);

CREATE INDEX login_sessions_user ON public.login_sessions USING btree (user_id, last_seen_at DESC);

CREATE INDEX node_locks_expiry ON public.node_locks USING btree (expires_at);

CREATE INDEX node_locks_node ON public.node_locks USING btree (node_id);

CREATE INDEX node_locks_owner ON public.node_locks USING btree (owner_id, expires_at);

CREATE INDEX node_properties_node ON public.node_properties USING btree (node_id);

CREATE INDEX nodes_blob ON public.nodes USING btree (blob) WHERE (blob IS NOT NULL);

CREATE UNIQUE INDEX nodes_live_name ON public.nodes USING btree (parent_id, name) WHERE (trashed_at IS NULL);

CREATE INDEX nodes_parent ON public.nodes USING btree (parent_id);

CREATE INDEX nodes_recent ON public.nodes USING btree (owner_id, mtime DESC) WHERE ((NOT is_dir) AND (trashed_at IS NULL));

CREATE UNIQUE INDEX nodes_root ON public.nodes USING btree (owner_id) WHERE (parent_id IS NULL);

CREATE INDEX nodes_search ON public.nodes USING gin (owner_id, lower((name COLLATE "und-x-icu")) public.gin_trgm_ops);

CREATE INDEX nodes_trash ON public.nodes USING btree (owner_id, trashed_at DESC) WHERE (trashed_at IS NOT NULL);

CREATE UNIQUE INDEX notices_app_password ON public.notices USING btree (user_id, message) WHERE ((kind = 'app_password_needed'::text) AND (read_at IS NULL));

CREATE INDEX notices_user ON public.notices USING btree (user_id, id DESC);

CREATE UNIQUE INDEX oidc_providers_client ON public.oidc_providers USING btree (issuer, client_id);

CREATE UNIQUE INDEX oidc_providers_slug ON public.oidc_providers USING btree (slug);

CREATE INDEX outgoing_messages_due ON public.outgoing_messages USING btree (send_at) WHERE (state = ANY (ARRAY['waiting'::text, 'sending'::text]));

CREATE INDEX outgoing_messages_sent_by ON public.outgoing_messages USING btree (user_id, created_at);

CREATE INDEX passkeys_user ON public.passkeys USING btree (user_id);

CREATE INDEX plugin_artwork_blob_hash ON public.plugin_artwork USING btree (blob_hash);

CREATE INDEX plugin_artwork_sha256 ON public.plugin_artwork USING btree (sha256);

CREATE INDEX plugin_blobs_blob ON public.plugin_blobs USING btree (blob);

CREATE INDEX plugin_blobs_plugin ON public.plugin_blobs USING btree (plugin_id, tenant) WHERE is_kept;

CREATE INDEX plugin_blobs_uploaded_by ON public.plugin_blobs USING btree (uploaded_by, plugin_id) WHERE (NOT is_kept);

CREATE INDEX plugin_claims_plugin ON public.plugin_claims USING btree (plugin_id);

CREATE INDEX plugin_component_artifacts_blob_hash ON public.plugin_component_artifacts USING btree (blob_hash);

CREATE INDEX plugin_component_assets_blob ON public.plugin_component_assets USING btree (blob_hash);

CREATE INDEX plugin_component_assets_br_blob ON public.plugin_component_assets USING btree (br_blob_hash) WHERE (br_blob_hash IS NOT NULL);

CREATE UNIQUE INDEX plugin_component_grants_port ON public.plugin_component_grants USING btree (capability, resource) WHERE (capability = ANY (ARRAY['inbound'::text, 'inbound-plain'::text]));

CREATE INDEX plugin_component_members_artifact ON public.plugin_component_members USING btree (plugin_id, digest);

CREATE INDEX plugin_component_pages_assets ON public.plugin_component_pages USING btree (plugin_id, assets_digest) WHERE (assets_digest IS NOT NULL);

CREATE INDEX plugin_file_grants_node ON public.plugin_file_grants USING btree (node_id);

CREATE INDEX plugin_file_seen_parent ON public.plugin_file_seen USING btree (scope, tenant, plugin_id, root_id, parent_id);

CREATE INDEX plugin_file_seen_roots ON public.plugin_file_seen USING btree (scope) WHERE (node_id = root_id);

CREATE INDEX plugin_live_members_person ON public.plugin_live_members USING btree (person);

CREATE INDEX plugin_live_members_room ON public.plugin_live_members USING btree (tenant, plugin_id, kind, resource_id);

CREATE INDEX plugin_live_members_stream ON public.plugin_live_members USING btree (stream);

CREATE INDEX plugin_live_ops_batch ON public.plugin_live_ops USING btree (tenant, plugin_id, kind, resource_id, person, batch);

CREATE INDEX plugin_resource_shares_everyone ON public.plugin_resource_shares USING btree (tenant, plugin_id, kind, resource_id) WHERE everyone;

CREATE INDEX plugin_resource_shares_group ON public.plugin_resource_shares USING btree (group_id);

CREATE INDEX plugin_resource_shares_user ON public.plugin_resource_shares USING btree (user_id);

CREATE INDEX plugin_resources_owner ON public.plugin_resources USING btree (owner_id);

CREATE INDEX plugin_search_entries_subject ON public.plugin_search_entries USING btree (tenant, plugin_id, (((about -> 0) ->> 'kind'::text)), (((about -> 0) ->> 'id'::text)));

CREATE INDEX plugin_work_due ON public.plugin_work USING btree (run_at) WHERE (failed_at IS NULL);

CREATE INDEX plugin_work_plugin ON public.plugin_work USING btree (plugin_id);

CREATE UNIQUE INDEX plugin_work_waiting_key ON public.plugin_work USING btree (scope, tenant, plugin_id, kind, name, job_key) WHERE ((job_key IS NOT NULL) AND (claimed_until IS NULL) AND (failed_at IS NULL));

CREATE INDEX search_chunk_locators ON public.search_chunk USING gin (locators);

CREATE INDEX search_chunk_tsv ON public.search_chunk USING gin (tsv);

CREATE INDEX search_doc_author ON public.search_doc USING btree (author_id, modified_at DESC);

CREATE INDEX search_doc_locators ON public.search_doc USING gin (locators);

CREATE INDEX search_doc_restricted ON public.search_doc USING btree (ref_id) WHERE ((kind = 2) AND ((locators[1] >> 56) = 7));

CREATE INDEX search_doc_title_trgm ON public.search_doc USING gin (lower(title) public.gin_trgm_ops);

CREATE INDEX search_doc_title_tsv ON public.search_doc USING gin (title_tsv);

CREATE INDEX search_outbox_claimed ON public.search_outbox USING btree (claimed_at) WHERE (claimed_by IS NOT NULL);

CREATE UNIQUE INDEX search_outbox_pending ON public.search_outbox USING btree (kind, ref_id, lane) WHERE (claimed_by IS NULL);

CREATE INDEX search_outbox_ready ON public.search_outbox USING btree (lane, run_after, id) WHERE ((claimed_by IS NULL) AND (attempts < 10));

CREATE INDEX shares_expiry ON public.shares USING btree (expires_at) WHERE (expires_at IS NOT NULL);

CREATE UNIQUE INDEX shares_group ON public.shares USING btree (group_id, node_id) WHERE (group_id IS NOT NULL);

CREATE INDEX shares_node ON public.shares USING btree (node_id);

CREATE INDEX shares_sharer ON public.shares USING btree (sharer_id);

CREATE UNIQUE INDEX shares_user ON public.shares USING btree (user_id, node_id) WHERE (user_id IS NOT NULL);

CREATE INDEX sign_in_steps_expiry ON public.sign_in_steps USING btree (expires_at);

CREATE INDEX sign_in_steps_user ON public.sign_in_steps USING btree (user_id);

CREATE INDEX stars_node ON public.stars USING btree (node_id);

CREATE INDEX suite_notifications_by_user ON public.suite_notifications USING btree (user_id, id DESC);

CREATE INDEX suite_notifications_of_plugins ON public.suite_notifications USING btree (app, plugin_tenant) WHERE (plugin_tenant IS NOT NULL);

CREATE INDEX team_folder_groups_group ON public.team_folder_groups USING btree (group_id);

CREATE UNIQUE INDEX team_folders_live_name ON public.team_folders USING btree (lower(name)) WHERE (deleted_at IS NULL);

CREATE INDEX upload_reservations_renewed ON public.upload_reservations USING btree (renewed_at);

CREATE INDEX upload_reservations_user ON public.upload_reservations USING btree (user_id);

CREATE INDEX user_invitations_open ON public.user_invitations USING btree (expires_at) WHERE ((used_at IS NULL) AND (revoked_at IS NULL));

CREATE INDEX users_deleted ON public.users USING btree (deleted_at) WHERE (deleted_at IS NOT NULL);

CREATE UNIQUE INDEX users_email ON public.users USING btree (lower(email)) WHERE email_confirmed;

CREATE INDEX users_ended ON public.users USING btree (id) WHERE (is_disabled OR (deleted_at IS NOT NULL));

CREATE INDEX users_search_trgm ON public.users USING gin (lower(((((username || ' '::text) || display_name) || ' '::text) || email)) public.gin_trgm_ops);

CREATE UNIQUE INDEX users_username ON public.users USING btree (lower(username));

CREATE INDEX versions_blob ON public.versions USING btree (blob);

CREATE INDEX versions_node ON public.versions USING btree (node_id, id DESC);

CREATE INDEX versions_owner ON public.versions USING btree (owner_id, id);

CREATE TRIGGER account_changes_tell_plugin_room_rights AFTER DELETE OR UPDATE OF is_admin, is_disabled, deleted_at ON public.users FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER audit_events_no_change BEFORE DELETE OR UPDATE ON public.audit_events FOR EACH ROW EXECUTE FUNCTION public.audit_events_append_only();

CREATE TRIGGER audit_events_no_truncate BEFORE TRUNCATE ON public.audit_events FOR EACH STATEMENT EXECUTE FUNCTION public.audit_events_append_only();

CREATE TRIGGER group_members_came AFTER INSERT ON public.group_members REFERENCING NEW TABLE AS touched FOR EACH STATEMENT EXECUTE FUNCTION public.group_members_changed();

CREATE TRIGGER group_members_left AFTER DELETE ON public.group_members REFERENCING OLD TABLE AS touched FOR EACH STATEMENT EXECUTE FUNCTION public.group_members_changed();

CREATE TRIGGER groups_removal_for_plugins AFTER DELETE ON public.groups FOR EACH ROW EXECUTE FUNCTION public.plugin_work_announce_removal('group.removed', 'group');

CREATE TRIGGER login_sessions_ended AFTER DELETE ON public.login_sessions FOR EACH ROW EXECUTE FUNCTION public.recheck_session();

CREATE TRIGGER moves_tell_plugin_room_rights AFTER DELETE OR UPDATE OF parent_id, trashed_at, owner_id ON public.nodes FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER nodes_counted_in AFTER INSERT ON public.nodes REFERENCING NEW TABLE AS added FOR EACH STATEMENT EXECUTE FUNCTION public.nodes_counted_in();

CREATE TRIGGER nodes_counted_out AFTER DELETE ON public.nodes REFERENCING OLD TABLE AS removed FOR EACH STATEMENT EXECUTE FUNCTION public.nodes_counted_out();

CREATE TRIGGER nodes_dead_blob AFTER DELETE ON public.nodes FOR EACH ROW EXECUTE FUNCTION public.mark_dead_blob();

CREATE TRIGGER notices_news AFTER INSERT ON public.notices FOR EACH ROW EXECUTE FUNCTION public.tell_news();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.outgoing_messages FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_blobs FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_component_settings FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_file_grants FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_file_seen FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_job_schedules FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_keys FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_live_documents FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_live_members FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_open_defaults FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_resources FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_search_entries FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_secrets FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_servers FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_webhooks FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_work FOR EACH ROW WHEN ((new.plugin_id <> 'platform'::text)) EXECUTE FUNCTION public.refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.suite_notifications FOR EACH ROW WHEN ((new.plugin_tenant IS NOT NULL)) EXECUTE FUNCTION public.refuse_row_of_absent_app();

CREATE TRIGGER passkey_added_ends_logins AFTER INSERT ON public.passkeys FOR EACH ROW EXECUTE FUNCTION public.factor_added();

CREATE CONSTRAINT TRIGGER password_raises_plugin_rights AFTER UPDATE OF password ON public.users DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((old.password IS DISTINCT FROM new.password)) EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER plugin_artwork_releases_blob AFTER DELETE ON public.plugin_artwork FOR EACH ROW EXECUTE FUNCTION public.release_component_blob();

CREATE TRIGGER plugin_blobs_dead_blob AFTER DELETE ON public.plugin_blobs FOR EACH ROW EXECUTE FUNCTION public.mark_dead_blob();

CREATE TRIGGER plugin_component_artifact_releases_blob AFTER DELETE ON public.plugin_component_artifacts FOR EACH ROW EXECUTE FUNCTION public.release_component_blob();

CREATE TRIGGER plugin_component_asset_releases_blobs AFTER DELETE ON public.plugin_component_assets FOR EACH ROW EXECUTE FUNCTION public.release_component_asset_blobs();

CREATE TRIGGER plugin_component_edges_immutable BEFORE UPDATE ON public.plugin_component_edges FOR EACH ROW EXECUTE FUNCTION public.refuse_component_generation_change();

CREATE TRIGGER plugin_component_generations_immutable BEFORE UPDATE ON public.plugin_component_generations FOR EACH ROW EXECUTE FUNCTION public.refuse_component_generation_change();

CREATE TRIGGER plugin_component_identity_guard BEFORE UPDATE ON public.plugins FOR EACH ROW WHEN (((old.runtime = 'component'::text) OR (new.runtime = 'component'::text))) EXECUTE FUNCTION public.guard_component_identity();

CREATE TRIGGER plugin_component_members_immutable BEFORE UPDATE ON public.plugin_component_members FOR EACH ROW EXECUTE FUNCTION public.refuse_component_generation_change();

CREATE TRIGGER plugin_component_publishers_immutable BEFORE UPDATE ON public.plugin_component_publishers FOR EACH ROW EXECUTE FUNCTION public.refuse_component_generation_change();

CREATE TRIGGER plugin_drops_artwork AFTER DELETE ON public.plugins FOR EACH ROW EXECUTE FUNCTION public.drop_plugin_artwork();

CREATE TRIGGER plugin_file_grants_wake_the_servers AFTER INSERT OR DELETE OR UPDATE ON public.plugin_file_grants FOR EACH ROW EXECUTE FUNCTION public.announce_plugin_work();

CREATE TRIGGER plugin_registry_drops_artwork AFTER DELETE ON public.plugin_registries FOR EACH ROW EXECUTE FUNCTION public.drop_registry_artwork();

CREATE TRIGGER plugin_resource_releases_live_document AFTER DELETE ON public.plugin_resources FOR EACH ROW EXECUTE FUNCTION public.release_live_document();

CREATE TRIGGER plugin_subscriptions_wake_the_servers AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_subscriptions FOR EACH ROW EXECUTE FUNCTION public.announce_plugin_work();

CREATE TRIGGER plugin_work_wakes_the_servers AFTER INSERT OR UPDATE OF run_at ON public.plugin_work FOR EACH ROW EXECUTE FUNCTION public.announce_plugin_work();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.exposure_policies DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.iam_rules DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.network_zones DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_approvals DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_artifacts DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_authorities DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_generations DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_grants DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_members DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_revoked_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_scopes DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_servers DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER DELETE OR UPDATE OF runtime, enabled, status, component_generation ON public.plugins DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR UPDATE ON public.settings DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((new.key = 'instance.apps_off'::text)) EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER UPDATE OF is_admin, is_disabled ON public.users DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (((old.is_admin IS DISTINCT FROM new.is_admin) OR (old.is_disabled IS DISTINCT FROM new.is_disabled))) EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER refused_raises_plugin_rights AFTER INSERT OR UPDATE ON public.settings DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((new.key = 'network.refused'::text)) EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER removal_of_refused_raises_plugin_rights AFTER DELETE ON public.settings DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((old.key = 'network.refused'::text)) EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER removal_raises_plugin_rights AFTER DELETE ON public.app_tokens DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER removal_raises_plugin_rights AFTER DELETE ON public.settings DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((old.key = 'instance.apps_off'::text)) EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER removal_raises_plugin_rights AFTER DELETE ON public.users DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER search_nodes_delete AFTER DELETE ON public.nodes FOR EACH ROW EXECUTE FUNCTION public.search_nodes_changed();

CREATE TRIGGER search_nodes_insert AFTER INSERT ON public.nodes FOR EACH ROW EXECUTE FUNCTION public.search_nodes_changed();

CREATE TRIGGER search_nodes_update AFTER UPDATE OF name, parent_id, blob, trashed_at, owner_id ON public.nodes FOR EACH ROW EXECUTE FUNCTION public.search_nodes_changed();

CREATE TRIGGER suite_notifications_badge_added AFTER INSERT ON public.suite_notifications REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.tell_badge();

CREATE TRIGGER suite_notifications_badge_withdrawn AFTER DELETE ON public.suite_notifications REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.tell_badge();

CREATE TRIGGER suite_notifications_news AFTER INSERT OR UPDATE OF title, details, href ON public.suite_notifications FOR EACH ROW EXECUTE FUNCTION public.tell_news();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.group_members FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.iam_rules FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.plugin_file_grants FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.plugin_live_guards FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.plugin_resource_shares FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.plugin_resources FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.shares FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.team_folder_groups FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR DELETE OR UPDATE OR TRUNCATE ON public.team_folders FOR EACH STATEMENT EXECUTE FUNCTION public.tell_plugin_room_rights();

CREATE TRIGGER totp_confirmed_ends_logins AFTER UPDATE ON public.user_security FOR EACH ROW WHEN (((old.totp_confirmed_at IS NULL) AND (new.totp_confirmed_at IS NOT NULL))) EXECUTE FUNCTION public.factor_added();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.app_tokens FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.exposure_policies FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.iam_rules FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.network_zones FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_approvals FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_artifacts FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_authorities FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_edges FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_generations FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_grants FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_members FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_revoked_edges FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_scopes FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_servers FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugins FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.settings FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.users FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER users_disabled AFTER UPDATE OF is_disabled ON public.users FOR EACH ROW WHEN (new.is_disabled) EXECUTE FUNCTION public.recheck_user();

CREATE TRIGGER users_end_sessions BEFORE UPDATE ON public.users FOR EACH ROW WHEN (((new.is_disabled AND (NOT old.is_disabled)) OR (old.is_admin AND (NOT new.is_admin)) OR (new.password IS DISTINCT FROM old.password))) EXECUTE FUNCTION public.users_end_sessions();

CREATE TRIGGER users_removal_for_plugins AFTER DELETE ON public.users FOR EACH ROW WHEN ((NOT old.is_team)) EXECUTE FUNCTION public.plugin_work_announce_removal('person.removed', 'person');

CREATE TRIGGER users_switched_for_groups AFTER UPDATE OF is_disabled ON public.users FOR EACH ROW WHEN ((new.is_disabled IS DISTINCT FROM old.is_disabled)) EXECUTE FUNCTION public.group_member_switched();

CREATE TRIGGER versions_counted_in AFTER INSERT ON public.versions REFERENCING NEW TABLE AS added FOR EACH STATEMENT EXECUTE FUNCTION public.versions_counted_in();

CREATE TRIGGER versions_counted_out AFTER DELETE ON public.versions REFERENCING OLD TABLE AS removed FOR EACH STATEMENT EXECUTE FUNCTION public.versions_counted_out();

CREATE TRIGGER versions_dead_blob AFTER DELETE ON public.versions FOR EACH ROW EXECUTE FUNCTION public.mark_dead_blob();

CREATE TRIGGER versions_owner_fill BEFORE INSERT ON public.versions FOR EACH ROW EXECUTE FUNCTION public.versions_set_owner();

ALTER TABLE ONLY public.agent_token_apps
    ADD CONSTRAINT agent_token_apps_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.agent_token_apps
    ADD CONSTRAINT agent_token_apps_token_id_fkey FOREIGN KEY (token_id) REFERENCES public.agent_tokens(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.agent_token_folders
    ADD CONSTRAINT agent_token_folders_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.agent_token_folders
    ADD CONSTRAINT agent_token_folders_token_id_fkey FOREIGN KEY (token_id) REFERENCES public.agent_tokens(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.agent_tokens
    ADD CONSTRAINT agent_tokens_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.app_tokens
    ADD CONSTRAINT app_tokens_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.app_tokens
    ADD CONSTRAINT app_tokens_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.exposure_policies
    ADD CONSTRAINT exposure_policies_min_zone_id_fkey FOREIGN KEY (min_zone_id) REFERENCES public.network_zones(id) ON UPDATE CASCADE;

ALTER TABLE ONLY public.file_activity
    ADD CONSTRAINT file_activity_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.file_activity
    ADD CONSTRAINT file_activity_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.file_comments
    ADD CONSTRAINT file_comments_author_id_fkey FOREIGN KEY (author_id) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.file_comments
    ADD CONSTRAINT file_comments_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.file_counts
    ADD CONSTRAINT file_counts_owner_id_fkey FOREIGN KEY (owner_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.group_members
    ADD CONSTRAINT group_members_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.group_members
    ADD CONSTRAINT group_members_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.iam_rules
    ADD CONSTRAINT iam_rules_created_by_fkey FOREIGN KEY (created_by) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.identities
    ADD CONSTRAINT identities_provider_id_fkey FOREIGN KEY (provider_id) REFERENCES public.oidc_providers(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.identities
    ADD CONSTRAINT identities_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.known_devices
    ADD CONSTRAINT known_devices_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.login_flows
    ADD CONSTRAINT login_flows_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.login_sessions
    ADD CONSTRAINT login_sessions_provider_id_fkey FOREIGN KEY (provider_id) REFERENCES public.oidc_providers(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.login_sessions
    ADD CONSTRAINT login_sessions_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.node_locks
    ADD CONSTRAINT node_locks_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.node_locks
    ADD CONSTRAINT node_locks_owner_id_fkey FOREIGN KEY (owner_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.node_previews
    ADD CONSTRAINT node_previews_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.node_properties
    ADD CONSTRAINT node_properties_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.node_properties
    ADD CONSTRAINT node_properties_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.nodes
    ADD CONSTRAINT nodes_draft_by_fkey FOREIGN KEY (draft_by) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.nodes
    ADD CONSTRAINT nodes_modified_by_fkey FOREIGN KEY (modified_by) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.nodes
    ADD CONSTRAINT nodes_owner_id_fkey FOREIGN KEY (owner_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.nodes
    ADD CONSTRAINT nodes_parent_id_fkey FOREIGN KEY (parent_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.notices
    ADD CONSTRAINT notices_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.notification_preferences
    ADD CONSTRAINT notification_preferences_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.outgoing_messages
    ADD CONSTRAINT outgoing_messages_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.passkeys
    ADD CONSTRAINT passkeys_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_blobs
    ADD CONSTRAINT plugin_blobs_uploaded_by_fkey FOREIGN KEY (uploaded_by) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_claims
    ADD CONSTRAINT plugin_claims_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_approvals
    ADD CONSTRAINT plugin_component_approvals_consumer_consumer_digest_interf_fkey FOREIGN KEY (consumer, consumer_digest, interface_id) REFERENCES public.plugin_component_imports(plugin_id, digest, interface_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_approvals
    ADD CONSTRAINT plugin_component_approvals_provider_provider_digest_fkey FOREIGN KEY (provider, provider_digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_approvals
    ADD CONSTRAINT plugin_component_approvals_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_artifacts
    ADD CONSTRAINT plugin_component_artifacts_plugin_id_authority_fkey FOREIGN KEY (plugin_id, authority) REFERENCES public.plugin_component_publishers(plugin_id, authority);

ALTER TABLE ONLY public.plugin_component_artifacts
    ADD CONSTRAINT plugin_component_artifacts_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_assets
    ADD CONSTRAINT plugin_component_assets_plugin_id_digest_fkey FOREIGN KEY (plugin_id, digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_denials
    ADD CONSTRAINT plugin_component_denials_consumer_fkey FOREIGN KEY (consumer) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_denials
    ADD CONSTRAINT plugin_component_denials_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_earlier_editions
    ADD CONSTRAINT plugin_component_earlier_editions_plugin_id_digest_fkey FOREIGN KEY (plugin_id, digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_earlier_editions
    ADD CONSTRAINT plugin_component_earlier_editions_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_edges
    ADD CONSTRAINT plugin_component_edges_scope_generation_consumer_fkey FOREIGN KEY (scope, generation, consumer) REFERENCES public.plugin_component_members(scope, generation, plugin_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_edges
    ADD CONSTRAINT plugin_component_edges_scope_generation_provider_fkey FOREIGN KEY (scope, generation, provider) REFERENCES public.plugin_component_members(scope, generation, plugin_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_exports
    ADD CONSTRAINT plugin_component_exports_plugin_id_digest_fkey FOREIGN KEY (plugin_id, digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_generations
    ADD CONSTRAINT plugin_component_generations_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_grants
    ADD CONSTRAINT plugin_component_grants_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_grants
    ADD CONSTRAINT plugin_component_grants_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_imports
    ADD CONSTRAINT plugin_component_imports_plugin_id_digest_fkey FOREIGN KEY (plugin_id, digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_members
    ADD CONSTRAINT plugin_component_members_plugin_id_digest_fkey FOREIGN KEY (plugin_id, digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE RESTRICT;

ALTER TABLE ONLY public.plugin_component_members
    ADD CONSTRAINT plugin_component_members_scope_generation_fkey FOREIGN KEY (scope, generation) REFERENCES public.plugin_component_generations(scope, generation) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_migrations
    ADD CONSTRAINT plugin_component_migrations_plugin_id_digest_fkey FOREIGN KEY (plugin_id, digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_pages
    ADD CONSTRAINT plugin_component_pages_plugin_id_digest_fkey FOREIGN KEY (plugin_id, digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_publishers
    ADD CONSTRAINT plugin_component_publishers_authority_fkey FOREIGN KEY (authority) REFERENCES public.plugin_component_authorities(id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.plugin_component_publishers
    ADD CONSTRAINT plugin_component_publishers_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_refusals
    ADD CONSTRAINT plugin_component_refusals_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugins(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_refusals
    ADD CONSTRAINT plugin_component_refusals_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_revoked_edges
    ADD CONSTRAINT plugin_component_revoked_edge_scope_generation_consumer_in_fkey FOREIGN KEY (scope, generation, consumer, interface_id) REFERENCES public.plugin_component_edges(scope, generation, consumer, interface_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_settings
    ADD CONSTRAINT plugin_component_settings_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_settings
    ADD CONSTRAINT plugin_component_settings_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.plugin_component_subscriptions
    ADD CONSTRAINT plugin_component_subscriptions_consumer_consumer_digest_fkey FOREIGN KEY (consumer, consumer_digest) REFERENCES public.plugin_component_artifacts(plugin_id, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_component_subscriptions
    ADD CONSTRAINT plugin_component_subscriptions_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_file_grants
    ADD CONSTRAINT plugin_file_grants_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_file_grants
    ADD CONSTRAINT plugin_file_grants_person_id_fkey FOREIGN KEY (person_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_job_schedules
    ADD CONSTRAINT plugin_job_schedules_scope_fkey FOREIGN KEY (scope) REFERENCES public.plugin_component_scopes(scope) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_live_guards
    ADD CONSTRAINT plugin_live_guards_tenant_plugin_id_kind_resource_id_fkey FOREIGN KEY (tenant, plugin_id, kind, resource_id) REFERENCES public.plugin_resources(tenant, plugin_id, kind, resource_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_live_ops
    ADD CONSTRAINT plugin_live_ops_tenant_plugin_id_kind_resource_id_fkey FOREIGN KEY (tenant, plugin_id, kind, resource_id) REFERENCES public.plugin_live_documents(tenant, plugin_id, kind, resource_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_open_defaults
    ADD CONSTRAINT plugin_open_defaults_person_id_fkey FOREIGN KEY (person_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_resource_shares
    ADD CONSTRAINT plugin_resource_shares_created_by_fkey FOREIGN KEY (created_by) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.plugin_resource_shares
    ADD CONSTRAINT plugin_resource_shares_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_resource_shares
    ADD CONSTRAINT plugin_resource_shares_tenant_plugin_id_kind_resource_id_fkey FOREIGN KEY (tenant, plugin_id, kind, resource_id) REFERENCES public.plugin_resources(tenant, plugin_id, kind, resource_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_resource_shares
    ADD CONSTRAINT plugin_resource_shares_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_resources
    ADD CONSTRAINT plugin_resources_owner_id_fkey FOREIGN KEY (owner_id) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.plugin_sql_logins
    ADD CONSTRAINT plugin_sql_logins_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugin_sql_schemas(plugin_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_sql_migrations
    ADD CONSTRAINT plugin_sql_migrations_plugin_id_fkey FOREIGN KEY (plugin_id) REFERENCES public.plugin_sql_schemas(plugin_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.plugin_webhook_repeats
    ADD CONSTRAINT plugin_webhook_repeats_key_hash_fkey FOREIGN KEY (key_hash) REFERENCES public.plugin_webhooks(key_hash) ON UPDATE CASCADE ON DELETE CASCADE;

ALTER TABLE ONLY public.plugins
    ADD CONSTRAINT plugins_installed_by_fkey FOREIGN KEY (installed_by) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.plugins
    ADD CONSTRAINT plugins_source_registry_id_fkey FOREIGN KEY (source_registry_id) REFERENCES public.plugin_registries(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.recovery_codes
    ADD CONSTRAINT recovery_codes_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.search_chunk
    ADD CONSTRAINT search_chunk_doc_id_fkey FOREIGN KEY (doc_id) REFERENCES public.search_doc(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.shares
    ADD CONSTRAINT shares_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.shares
    ADD CONSTRAINT shares_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.shares
    ADD CONSTRAINT shares_sharer_id_fkey FOREIGN KEY (sharer_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.shares
    ADD CONSTRAINT shares_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.sign_in_steps
    ADD CONSTRAINT sign_in_steps_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.sso_memberships
    ADD CONSTRAINT sso_memberships_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.sso_memberships
    ADD CONSTRAINT sso_memberships_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.stars
    ADD CONSTRAINT stars_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.stars
    ADD CONSTRAINT stars_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.suite_notifications
    ADD CONSTRAINT suite_notifications_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.team_folder_groups
    ADD CONSTRAINT team_folder_groups_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.team_folder_groups
    ADD CONSTRAINT team_folder_groups_team_id_fkey FOREIGN KEY (team_id) REFERENCES public.team_folders(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.team_folders
    ADD CONSTRAINT team_folders_account_id_fkey FOREIGN KEY (account_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.team_folders
    ADD CONSTRAINT team_folders_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.user_avatars
    ADD CONSTRAINT user_avatars_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.user_invitations
    ADD CONSTRAINT user_invitations_created_by_fkey FOREIGN KEY (created_by) REFERENCES public.users(id) ON DELETE SET NULL;

ALTER TABLE ONLY public.user_preferences
    ADD CONSTRAINT user_preferences_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.user_security
    ADD CONSTRAINT user_security_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.versions
    ADD CONSTRAINT versions_node_id_fkey FOREIGN KEY (node_id) REFERENCES public.nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.versions
    ADD CONSTRAINT versions_owner_id_fkey FOREIGN KEY (owner_id) REFERENCES public.users(id) ON DELETE CASCADE;

REVOKE USAGE ON SCHEMA public FROM PUBLIC;

REVOKE ALL ON FUNCTION acloud_plugin_host.emit(of_scope text, effects jsonb) FROM PUBLIC;

REVOKE ALL ON FUNCTION acloud_plugin_host.put(of_plugin text, of_tenant text, of_scope text, effects jsonb) FROM PUBLIC;

REVOKE ALL ON FUNCTION acloud_plugin_host.record_migration(bigint, text, text, text, bigint, bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION acloud_plugin_host.tenant() FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_close(integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_creat(integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_create(oid) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_from_bytea(oid, bytea) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_get(oid) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_get(oid, bigint, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_lseek(integer, integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_lseek64(integer, bigint, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_open(oid, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_put(oid, bigint, bytea) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_tell(integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_tell64(integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_truncate(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_truncate64(integer, bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.lo_unlink(oid) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_lock(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_lock(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_lock_shared(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_lock_shared(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_unlock(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_unlock(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_unlock_all() FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_unlock_shared(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_unlock_shared(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_xact_lock(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_xact_lock(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_xact_lock_shared(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_advisory_xact_lock_shared(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_notify(text, text) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_sleep(double precision) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_sleep_for(interval) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_sleep_until(timestamp with time zone) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_lock(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_lock(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_lock_shared(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_lock_shared(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_xact_lock(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_xact_lock(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_xact_lock_shared(bigint) FROM PUBLIC;

REVOKE ALL ON FUNCTION pg_catalog.pg_try_advisory_xact_lock_shared(integer, integer) FROM PUBLIC;

REVOKE ALL ON FUNCTION public.announce_plugin_work() FROM PUBLIC;

REVOKE ALL ON FUNCTION public.plugin_notify(of_plugin text, of_tenant text, of_key text, notice jsonb) FROM PUBLIC;

REVOKE ALL ON FUNCTION public.plugin_work_announce_groups(changed bigint[]) FROM PUBLIC;

DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM pg_available_extension_versions
        WHERE name = 'vector' AND string_to_array(version, '.')::INT[] >= ARRAY[0, 8, 0]
    ) THEN
        CREATE EXTENSION IF NOT EXISTS vector;
        CREATE TABLE search_chunk_vec (
            chunk_id BIGINT PRIMARY KEY REFERENCES search_chunk (id) ON DELETE CASCADE,
            model TEXT NOT NULL,
            locators BIGINT[] NOT NULL,
            emb halfvec(384) NOT NULL
        );
        CREATE INDEX search_chunk_vec_hnsw ON search_chunk_vec USING hnsw (emb halfvec_cosine_ops);
        CREATE INDEX search_chunk_vec_locators ON search_chunk_vec USING gin (locators);
    END IF;
EXCEPTION WHEN OTHERS THEN
    RAISE NOTICE 'vector search tables skipped: %', SQLERRM;
END $$;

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

INSERT INTO public.network_zones (id, label, rank, cidrs, proxy_header_value, created_at)
VALUES
    ('public', 'Public', 0, '{}', 'public', EXTRACT(EPOCH FROM now())::bigint),
    ('vpn', 'VPN', 10, '{}', 'vpn', EXTRACT(EPOCH FROM now())::bigint),
    ('admin', 'Admin', 20, '{}', 'admin', EXTRACT(EPOCH FROM now())::bigint);

INSERT INTO public.plugin_registries (id, name, url, public_key_ed25519, enabled, etag, cached_index_json, synced_at, sync_error) VALUES ('official', 'a.cloud Official Registry', 'https://raw.githubusercontent.com/a-cloud-dev/registry/main/index.json', '4fbe307623e688eea1a533d7ec78e674064e54e0e3ce5c3a33103e1392fcad57', true, '', '{}', NULL, '');

INSERT INTO public.plugin_rights_revision (revision) VALUES (1);
