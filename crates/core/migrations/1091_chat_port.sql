CREATE INDEX chat_events_relates ON chat_events (room_id, (content -> 'm.relates_to' ->> 'event_id'))
    WHERE content -> 'm.relates_to' ->> 'event_id' IS NOT NULL;

CREATE INDEX chat_events_body ON chat_events USING gin ((content ->> 'body') gin_trgm_ops)
    WHERE event_type = 'm.room.message';

CREATE TABLE chat_port_keys (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    key TEXT NOT NULL,
    room_id TEXT,
    created_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, key)
);

CREATE FUNCTION plugin_work_announce_chat(people BIGINT[]) RETURNS VOID LANGUAGE sql AS $$
    INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
    SELECT s.scope, s.scope, 'platform', 'published', 'chat.changed', p.user_id::text,
        jsonb_build_object('subject', jsonb_build_object('kind', 'person', 'id', p.user_id::text)),
        m.micros, m.micros
    FROM plugin_component_scopes s,
        (SELECT DISTINCT unnest(people) AS user_id) p,
        (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
    WHERE s.active_generation > 0 AND EXISTS (SELECT 1 FROM plugin_component_subscriptions a
        WHERE a.scope = s.scope AND a.source = 'platform' AND a.name = 'chat.changed')
    ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key)
        WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
        DO NOTHING
$$;

CREATE FUNCTION chat_port_event_added() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM plugin_component_subscriptions
        WHERE source = 'platform' AND name = 'chat.changed') THEN
        PERFORM plugin_work_announce_chat(ARRAY(
            SELECT m.user_id FROM chat_memberships m
            JOIN (SELECT DISTINCT room_id FROM added) a ON a.room_id = m.room_id
            WHERE m.membership IN ('join', 'invite')
            UNION SELECT m.user_id FROM added a JOIN chat_memberships m
                ON m.room_id = a.room_id AND m.event_id = a.event_id));
    END IF;
    RETURN NULL;
END
$$;
CREATE TRIGGER chat_port_events AFTER INSERT ON chat_events
    REFERENCING NEW TABLE AS added FOR EACH STATEMENT EXECUTE FUNCTION chat_port_event_added();

CREATE FUNCTION chat_port_membership_changed() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM plugin_work_announce_chat(ARRAY[new.user_id]);
    RETURN NULL;
END
$$;
CREATE TRIGGER chat_port_memberships AFTER INSERT OR UPDATE ON chat_memberships
    FOR EACH ROW EXECUTE FUNCTION chat_port_membership_changed();
CREATE TRIGGER chat_port_receipts AFTER INSERT OR UPDATE ON chat_receipts
    FOR EACH ROW EXECUTE FUNCTION chat_port_membership_changed();
