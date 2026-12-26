CREATE CONSTRAINT TRIGGER removal_raises_plugin_rights
    AFTER DELETE ON app_tokens
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights
    AFTER TRUNCATE ON app_tokens
    FOR EACH STATEMENT EXECUTE FUNCTION raise_plugin_rights_revision();
