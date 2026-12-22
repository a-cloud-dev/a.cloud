ALTER TABLE dav_objects
    ADD COLUMN title TEXT NOT NULL DEFAULT '',
    ADD COLUMN categories TEXT[] NOT NULL DEFAULT '{}';

UPDATE dav_objects SET title = coalesce(
    btrim(substring(data FROM E'\n(?:FN|SUMMARY)(?:;[^:\r\n]*)?:([^\r\n]*)')), '');

CREATE INDEX dav_objects_title ON dav_objects (collection_id, (lower(title) COLLATE "C"), id);

ALTER TABLE dav_changes ADD COLUMN uid TEXT NOT NULL DEFAULT '';

UPDATE dav_changes c SET uid = o.uid FROM dav_objects o
WHERE o.collection_id = c.collection_id AND o.uri = c.uri;

CREATE FUNCTION public.plugin_work_announce_collection(collection bigint, of_kind text)
    RETURNS void LANGUAGE sql SET search_path = pg_catalog, pg_temp AS $$
    INSERT INTO public.plugin_work
        (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
    SELECT s.scope, s.scope, 'platform', 'published', 'collection.changed', collection::text,
        jsonb_build_object('subject', jsonb_build_object(
            'kind', CASE of_kind WHEN 'addressbook' THEN 'address-book' ELSE of_kind END,
            'id', collection::text)),
        m.micros, m.micros
    FROM public.plugin_component_scopes s,
        (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
    WHERE s.active_generation > 0 AND EXISTS (
        SELECT 1 FROM public.plugin_component_subscriptions a
        WHERE a.scope = s.scope AND a.source = 'platform' AND a.name = 'collection.changed')
    ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key)
        WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
        DO UPDATE SET created_at = excluded.created_at
$$;

CREATE FUNCTION public.plugin_work_collection_changed() RETURNS trigger
    LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        PERFORM public.plugin_work_announce_collection(OLD.id, OLD.kind);
    ELSE
        PERFORM public.plugin_work_announce_collection(NEW.id, NEW.kind);
    END IF;
    RETURN NULL;
END $$;

CREATE TRIGGER dav_collections_for_plugins AFTER INSERT OR UPDATE OR DELETE ON dav_collections
    FOR EACH ROW EXECUTE FUNCTION public.plugin_work_collection_changed();

CREATE FUNCTION public.plugin_work_share_changed() RETURNS trigger
    LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    PERFORM public.plugin_work_announce_collection(c.id, c.kind)
    FROM public.dav_collections c
    WHERE c.id = CASE TG_OP WHEN 'DELETE' THEN OLD.collection_id ELSE NEW.collection_id END;
    RETURN NULL;
END $$;

CREATE TRIGGER dav_shares_for_plugins AFTER INSERT OR UPDATE OR DELETE ON dav_shares
    FOR EACH ROW EXECUTE FUNCTION public.plugin_work_share_changed();
