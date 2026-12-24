ALTER TABLE users ADD COLUMN language TEXT NOT NULL DEFAULT '' CHECK (length(language) <= 16);
ALTER TABLE suite_notifications ADD COLUMN titles jsonb;

CREATE OR REPLACE FUNCTION public.plugin_notify(of_plugin text, of_tenant text, of_key text, notice jsonb)
    RETURNS void LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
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
