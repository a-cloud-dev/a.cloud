CREATE CONSTRAINT TRIGGER raises_plugin_rights
    AFTER INSERT OR UPDATE OR DELETE ON iam_rules
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights
    AFTER TRUNCATE ON iam_rules
    FOR EACH STATEMENT EXECUTE FUNCTION raise_plugin_rights_revision();
