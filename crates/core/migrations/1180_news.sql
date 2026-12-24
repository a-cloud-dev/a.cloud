CREATE FUNCTION tell_news() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'n:' || NEW.user_id);
    RETURN NULL;
END
$$;
CREATE TRIGGER suite_notifications_news AFTER INSERT OR UPDATE OF title, details, href
    ON suite_notifications FOR EACH ROW EXECUTE FUNCTION tell_news();
CREATE TRIGGER notices_news AFTER INSERT ON notices FOR EACH ROW EXECUTE FUNCTION tell_news();

CREATE FUNCTION recheck_session() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'c:' || OLD.user_id);
    RETURN NULL;
END
$$;
CREATE TRIGGER login_sessions_ended AFTER DELETE
    ON login_sessions FOR EACH ROW EXECUTE FUNCTION recheck_session();

CREATE FUNCTION recheck_user() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('acloud_news', 'c:' || NEW.id);
    RETURN NULL;
END
$$;
CREATE TRIGGER users_disabled AFTER UPDATE OF is_disabled
    ON users FOR EACH ROW WHEN (NEW.is_disabled) EXECUTE FUNCTION recheck_user();
