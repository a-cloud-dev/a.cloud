CREATE TABLE plugin_rights_revision (
    id boolean PRIMARY KEY DEFAULT true CHECK (id),
    revision bigint NOT NULL
);
INSERT INTO plugin_rights_revision (revision) VALUES (1);

CREATE TABLE plugin_rights_nodes (
    node text PRIMARY KEY CHECK (length(node) BETWEEN 1 AND 64),
    revision bigint NOT NULL
);

CREATE FUNCTION raise_plugin_rights_revision() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp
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

DO $$
DECLARE
    found text;
BEGIN
    FOREACH found IN ARRAY ARRAY[
        'plugin_component_scopes', 'plugin_component_generations', 'plugin_component_members',
        'plugin_component_edges', 'plugin_component_revoked_edges', 'plugin_component_approvals',
        'plugin_component_grants', 'plugin_component_authorities', 'plugin_component_artifacts',
        'network_zones', 'exposure_policies'
    ]
    LOOP
        EXECUTE format(
            'CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR UPDATE OR DELETE ON %I
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION raise_plugin_rights_revision()',
            found);
    END LOOP;
    FOREACH found IN ARRAY ARRAY[
        'plugin_component_scopes', 'plugin_component_generations', 'plugin_component_members',
        'plugin_component_edges', 'plugin_component_revoked_edges', 'plugin_component_approvals',
        'plugin_component_grants', 'plugin_component_authorities', 'plugin_component_artifacts',
        'network_zones', 'exposure_policies', 'plugins', 'users', 'settings'
    ]
    LOOP
        EXECUTE format(
            'CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON %I
             FOR EACH STATEMENT EXECUTE FUNCTION raise_plugin_rights_revision()',
            found);
    END LOOP;
END $$;

CREATE CONSTRAINT TRIGGER raises_plugin_rights
    AFTER UPDATE OF runtime, enabled, status, component_generation OR DELETE ON plugins
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights
    AFTER UPDATE OF is_admin, is_disabled ON users
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    WHEN ((OLD.is_admin, OLD.is_disabled) IS DISTINCT FROM (NEW.is_admin, NEW.is_disabled))
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER removal_raises_plugin_rights
    AFTER DELETE ON users
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights
    AFTER INSERT OR UPDATE ON settings
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    WHEN (NEW.key = 'instance.apps_off')
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER removal_raises_plugin_rights
    AFTER DELETE ON settings
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    WHEN (OLD.key = 'instance.apps_off')
    EXECUTE FUNCTION raise_plugin_rights_revision();
