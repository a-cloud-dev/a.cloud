CREATE CONSTRAINT TRIGGER password_raises_plugin_rights
    AFTER UPDATE OF password ON users
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    WHEN (OLD.password IS DISTINCT FROM NEW.password)
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER refused_raises_plugin_rights
    AFTER INSERT OR UPDATE ON settings
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    WHEN (NEW.key = 'network.refused')
    EXECUTE FUNCTION raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER removal_of_refused_raises_plugin_rights
    AFTER DELETE ON settings
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
    WHEN (OLD.key = 'network.refused')
    EXECUTE FUNCTION raise_plugin_rights_revision();

DROP TRIGGER users_auth_changed ON users;
DROP TRIGGER users_auth_deleted ON users;
DROP TRIGGER app_tokens_auth_deleted ON app_tokens;
DROP TRIGGER user_security_auth_changed ON user_security;
DROP TRIGGER passkeys_auth_changed ON passkeys;
DROP TRIGGER settings_auth_changed ON settings;
DROP FUNCTION notify_auth();
