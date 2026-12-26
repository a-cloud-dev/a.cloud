CREATE FUNCTION refuse_row_of_absent_plugin()
    RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    PERFORM 1 FROM public.plugins WHERE id = NEW.plugin_id FOR KEY SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'the app % is not installed', NEW.plugin_id
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE FUNCTION refuse_row_of_absent_app()
    RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    PERFORM 1 FROM public.plugins WHERE id = NEW.app FOR KEY SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'the app % is not installed', NEW.app
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_work
    FOR EACH ROW WHEN (NEW.plugin_id <> 'platform') EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_job_schedules
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_search_entries
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_blobs
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_file_grants
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_secrets
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_keys
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_servers
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_webhooks
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_component_settings
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_file_seen
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_live_members
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_live_documents
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_resources
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON plugin_open_defaults
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON outgoing_messages
    FOR EACH ROW EXECUTE FUNCTION refuse_row_of_absent_plugin();

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON suite_notifications
    FOR EACH ROW WHEN (NEW.plugin_tenant IS NOT NULL) EXECUTE FUNCTION refuse_row_of_absent_app();
