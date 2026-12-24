DROP TRIGGER dav_objects_alarms ON dav_objects;
DROP FUNCTION public.collection_alarm_changed();
DROP TRIGGER search_dav_object_changed ON dav_objects;
DROP TRIGGER dav_collections_for_plugins ON dav_collections;
DROP TRIGGER dav_shares_for_plugins ON dav_shares;
DROP FUNCTION public.plugin_work_collection_changed(), public.plugin_work_share_changed();
DROP FUNCTION public.plugin_work_announce_collection(bigint, text);

DROP TABLE collection_alarm_due, collection_alarms_sent, calendar_reminders_sent,
    calendar_subscriptions, calendar_settings, dav_inbox;

DELETE FROM iam_rules WHERE scope_kind = 'collection'
    AND scope_id IN (SELECT id FROM dav_collections WHERE kind = 'calendar');
DELETE FROM dav_collections WHERE kind = 'calendar';
DELETE FROM dav_shares WHERE role = 'busy';
DELETE FROM search_doc WHERE kind = 6;
DELETE FROM search_outbox WHERE kind = 6;
DELETE FROM plugin_work WHERE name = 'collection.alarm' OR payload -> 'subject' ->> 'kind' = 'calendar';
DELETE FROM plugin_component_subscriptions WHERE source = 'platform' AND name = 'collection.alarm';
DELETE FROM plugin_component_grants WHERE capability = 'acloud:platform/scheduling';
DELETE FROM notification_preferences WHERE app = 'calendar';
DELETE FROM exposure_policies WHERE target_kind = 'app' AND target_id = 'calendar';

DROP INDEX dav_objects_range, dav_objects_class, dav_collections_default;
ALTER TABLE dav_collections DROP COLUMN kind, DROP COLUMN timezone, DROP COLUMN components;
ALTER TABLE dav_objects DROP COLUMN component, DROP COLUMN first_start, DROP COLUMN last_end,
    DROP COLUMN is_recurring, DROP COLUMN class;
ALTER TABLE dav_collections ADD UNIQUE (owner_id, uri);
CREATE UNIQUE INDEX dav_collections_default ON dav_collections (owner_id) WHERE is_default;
ALTER TABLE dav_shares DROP CONSTRAINT dav_shares_role_check,
    ADD CONSTRAINT dav_shares_role_check CHECK (role IN ('view', 'edit', 'manage'));

CREATE OR REPLACE FUNCTION search_dav_object_changed() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM search_touch(7::smallint, CASE TG_OP WHEN 'DELETE' THEN OLD.id ELSE NEW.id END,
        CASE TG_OP WHEN 'DELETE' THEN 2 ELSE 1 END::smallint, 0::smallint, 0);
    RETURN NULL;
END $$;
CREATE TRIGGER search_dav_object_changed AFTER INSERT OR UPDATE OF data, collection_id OR DELETE ON dav_objects
    FOR EACH ROW EXECUTE FUNCTION search_dav_object_changed();

CREATE FUNCTION public.plugin_work_collection_changed() RETURNS trigger
    LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    changed jsonb := to_jsonb(CASE TG_OP WHEN 'DELETE' THEN OLD ELSE NEW END);
    collection text := coalesce(changed ->> 'collection_id', changed ->> 'id');
BEGIN
    INSERT INTO public.plugin_work
        (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
    SELECT s.scope, s.scope, 'platform', 'published', 'collection.changed', collection,
        jsonb_build_object('subject', jsonb_build_object('kind', 'address-book', 'id', collection)),
        m.micros, m.micros
    FROM public.plugin_component_scopes s,
        (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
    WHERE s.active_generation > 0 AND EXISTS (
        SELECT 1 FROM public.plugin_component_subscriptions a
        WHERE a.scope = s.scope AND a.source = 'platform' AND a.name = 'collection.changed')
    ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key)
        WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
        DO UPDATE SET created_at = excluded.created_at;
    RETURN NULL;
END $$;
CREATE TRIGGER dav_collections_for_plugins AFTER INSERT OR UPDATE OR DELETE ON dav_collections
    FOR EACH ROW EXECUTE FUNCTION public.plugin_work_collection_changed();
CREATE TRIGGER dav_shares_for_plugins AFTER INSERT OR UPDATE OR DELETE ON dav_shares
    FOR EACH ROW EXECUTE FUNCTION public.plugin_work_collection_changed();
