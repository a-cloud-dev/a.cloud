CREATE TABLE collection_alarm_due (
    object_id BIGINT PRIMARY KEY REFERENCES dav_objects ON DELETE CASCADE,
    due_at BIGINT NOT NULL,
    revision BIGINT NOT NULL DEFAULT 0
);

CREATE INDEX collection_alarm_due_next ON collection_alarm_due (due_at, object_id);

CREATE TABLE collection_alarms_sent (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    collection_id BIGINT NOT NULL REFERENCES dav_collections ON DELETE CASCADE,
    uid TEXT NOT NULL,
    starts_at BIGINT NOT NULL,
    minutes INTEGER NOT NULL,
    PRIMARY KEY (user_id, collection_id, uid, starts_at, minutes)
);

CREATE INDEX collection_alarms_sent_age ON collection_alarms_sent (starts_at);

INSERT INTO collection_alarm_due (object_id, due_at)
SELECT id, 0 FROM dav_objects
WHERE component = 'VEVENT' AND position('BEGIN:VALARM' in data) > 0;

CREATE FUNCTION public.collection_alarm_changed() RETURNS trigger
    LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    IF NEW.component = 'VEVENT' AND position('BEGIN:VALARM' in NEW.data) > 0 THEN
        INSERT INTO public.collection_alarm_due AS d (object_id, due_at) VALUES (NEW.id, 0)
        ON CONFLICT (object_id) DO UPDATE SET due_at = 0, revision = d.revision + 1;
    ELSE
        DELETE FROM public.collection_alarm_due WHERE object_id = NEW.id;
    END IF;
    RETURN NULL;
END $$;

CREATE TRIGGER dav_objects_alarms AFTER INSERT OR UPDATE OF data, collection_id ON dav_objects
    FOR EACH ROW EXECUTE FUNCTION public.collection_alarm_changed();
