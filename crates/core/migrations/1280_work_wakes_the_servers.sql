CREATE FUNCTION announce_plugin_work() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    PERFORM pg_notify('acloud_plugin_work', '');
    RETURN NULL;
END $$;

REVOKE ALL ON FUNCTION announce_plugin_work() FROM PUBLIC;

CREATE TRIGGER plugin_work_wakes_the_servers AFTER INSERT OR UPDATE OF run_at ON plugin_work
    FOR EACH ROW EXECUTE FUNCTION announce_plugin_work();
CREATE TRIGGER plugin_file_grants_wake_the_servers AFTER INSERT OR UPDATE OR DELETE ON plugin_file_grants
    FOR EACH ROW EXECUTE FUNCTION announce_plugin_work();
CREATE TRIGGER plugin_subscriptions_wake_the_servers
    AFTER INSERT OR UPDATE OR DELETE ON plugin_component_subscriptions
    FOR EACH ROW EXECUTE FUNCTION announce_plugin_work();
