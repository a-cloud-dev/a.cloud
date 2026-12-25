CREATE FUNCTION public.tell_badge() RETURNS TRIGGER LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'b:' || told.user_id || ':' || told.app)
    FROM (SELECT DISTINCT user_id, app FROM changed WHERE plugin_tenant = 'default') AS told;
    RETURN NULL;
EXCEPTION WHEN OTHERS THEN
    RAISE WARNING 'a badge signal was lost: %', SQLERRM;
    RETURN NULL;
END
$$;
CREATE TRIGGER suite_notifications_badge_added AFTER INSERT ON public.suite_notifications
    REFERENCING NEW TABLE AS changed
    FOR EACH STATEMENT EXECUTE FUNCTION public.tell_badge();
CREATE TRIGGER suite_notifications_badge_withdrawn AFTER DELETE ON public.suite_notifications
    REFERENCING OLD TABLE AS changed
    FOR EACH STATEMENT EXECUTE FUNCTION public.tell_badge();
