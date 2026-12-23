CREATE TABLE mail_heads (
    mailbox_id BIGINT NOT NULL REFERENCES mail_mailboxes ON DELETE CASCADE,
    thread_id BIGINT NOT NULL,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    latest_at BIGINT NOT NULL,
    latest_message BIGINT NOT NULL,
    messages BIGINT NOT NULL,
    unread BIGINT NOT NULL,
    is_starred BOOLEAN NOT NULL,
    is_draft BOOLEAN NOT NULL,
    has_attachment BOOLEAN NOT NULL,
    seq BIGINT NOT NULL,
    PRIMARY KEY (mailbox_id, thread_id)
);
CREATE INDEX mail_heads_list ON mail_heads (mailbox_id, latest_at DESC, thread_id DESC) WHERE messages > 0;
CREATE INDEX mail_heads_all ON mail_heads (user_id, latest_at DESC, thread_id DESC) WHERE messages > 0;
CREATE INDEX mail_heads_thread ON mail_heads (thread_id);
CREATE INDEX mail_heads_seq ON mail_heads (user_id, seq);

CREATE TABLE mail_change_counters (
    user_id BIGINT PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    seq BIGINT NOT NULL,
    mailboxes_seq BIGINT NOT NULL DEFAULT 0
);

CREATE FUNCTION mail_refresh_heads(mailboxes BIGINT[], threads BIGINT[]) RETURNS VOID LANGUAGE sql AS $$
    WITH pairs AS (
        SELECT DISTINCT p.mailbox_id, p.thread_id, b.user_id
        FROM unnest(mailboxes, threads) AS p(mailbox_id, thread_id)
        JOIN mail_mailboxes b ON b.id = p.mailbox_id
        JOIN users u ON u.id = b.user_id
    ), bumped AS (
        INSERT INTO mail_change_counters (user_id, seq)
        SELECT DISTINCT user_id, 1 FROM pairs ORDER BY user_id
        ON CONFLICT (user_id) DO UPDATE SET seq = mail_change_counters.seq + 1
        RETURNING user_id, seq
    )
    INSERT INTO mail_heads (mailbox_id, thread_id, user_id, latest_at, latest_message, messages,
        unread, is_starred, is_draft, has_attachment, seq)
    SELECT p.mailbox_id, p.thread_id, p.user_id, coalesce(s.latest_at, 0),
        coalesce(s.latest_message, 0), coalesce(s.messages, 0), coalesce(s.unread, 0),
        coalesce(s.is_starred, false), coalesce(s.is_draft, false),
        coalesce(s.has_attachment, false), b.seq
    FROM pairs p
    JOIN bumped b ON b.user_id = p.user_id
    LEFT JOIN LATERAL (
        SELECT max(m.internal_date) AS latest_at,
            (array_agg(m.id ORDER BY m.internal_date DESC, m.id DESC))[1] AS latest_message,
            count(*) AS messages, count(*) FILTER (WHERE NOT x.is_seen) AS unread,
            bool_or(x.is_flagged) AS is_starred, bool_or(x.is_draft) AS is_draft,
            bool_or(m.has_attachment) AS has_attachment
        FROM (SELECT id, internal_date, has_attachment FROM mail_messages
            WHERE thread_id = p.thread_id OFFSET 0) m
        JOIN LATERAL (SELECT is_seen, is_flagged, is_draft FROM mail_mailbox_messages
            WHERE message_id = m.id AND mailbox_id + 0 = p.mailbox_id OFFSET 0) x ON true
        HAVING count(*) > 0
    ) s ON true
    ORDER BY p.mailbox_id, p.thread_id
    ON CONFLICT (mailbox_id, thread_id) DO UPDATE SET latest_at = excluded.latest_at,
        latest_message = excluded.latest_message, messages = excluded.messages,
        unread = excluded.unread, is_starred = excluded.is_starred, is_draft = excluded.is_draft,
        has_attachment = excluded.has_attachment, seq = excluded.seq
$$;

CREATE FUNCTION mail_heads_of_placements() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM mail_refresh_heads(array_agg(c.mailbox_id), array_agg(m.thread_id))
    FROM changed c JOIN mail_messages m ON m.id = c.message_id;
    RETURN NULL;
END
$$;
CREATE TRIGGER mail_heads_placed AFTER INSERT ON mail_mailbox_messages
    REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION mail_heads_of_placements();
CREATE TRIGGER mail_heads_marked AFTER UPDATE ON mail_mailbox_messages
    REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION mail_heads_of_placements();
CREATE TRIGGER mail_heads_removed AFTER DELETE ON mail_mailbox_messages
    REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION mail_heads_of_placements();

CREATE FUNCTION mail_heads_of_merges() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM mail_refresh_heads(array_agg(x.mailbox_id), array_agg(t.thread_id))
    FROM before_rows o
    JOIN after_rows n ON n.id = o.id AND n.thread_id <> o.thread_id
    JOIN mail_mailbox_messages x ON x.message_id = n.id
    CROSS JOIN LATERAL (VALUES (o.thread_id), (n.thread_id)) AS t(thread_id);
    RETURN NULL;
END
$$;
CREATE TRIGGER mail_heads_merged AFTER UPDATE ON mail_messages
    REFERENCING OLD TABLE AS before_rows NEW TABLE AS after_rows
    FOR EACH STATEMENT EXECUTE FUNCTION mail_heads_of_merges();

CREATE FUNCTION mail_bump_mailboxes() RETURNS TRIGGER LANGUAGE plpgsql AS $$
DECLARE
    owner BIGINT := CASE WHEN TG_OP = 'DELETE' THEN old.user_id ELSE new.user_id END;
BEGIN
    INSERT INTO mail_change_counters (user_id, seq, mailboxes_seq)
    SELECT id, 1, 1 FROM users WHERE id = owner
    ON CONFLICT (user_id) DO UPDATE SET seq = mail_change_counters.seq + 1,
        mailboxes_seq = mail_change_counters.seq + 1;
    RETURN NULL;
END
$$;
CREATE TRIGGER mail_mailboxes_changed AFTER INSERT OR DELETE OR UPDATE OF name ON mail_mailboxes
    FOR EACH ROW EXECUTE FUNCTION mail_bump_mailboxes();

CREATE TABLE mail_outbox (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    key TEXT NOT NULL CHECK (length(key) BETWEEN 1 AND 128),
    draft_message BIGINT,
    envelope_from TEXT NOT NULL,
    recipients TEXT[] NOT NULL,
    message_id TEXT NOT NULL,
    subject TEXT NOT NULL,
    stored BYTEA,
    delivered BYTEA,
    send_at BIGINT NOT NULL,
    state TEXT NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting', 'sending', 'sent', 'failed')),
    error TEXT NOT NULL DEFAULT '',
    refused TEXT[] NOT NULL DEFAULT '{}',
    queue_id BIGINT,
    attempts INTEGER NOT NULL DEFAULT 0,
    claimed_until BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    UNIQUE (user_id, key)
);
CREATE INDEX mail_outbox_due ON mail_outbox (send_at) WHERE state IN ('waiting', 'sending');
CREATE INDEX mail_outbox_user ON mail_outbox (user_id, id DESC);
CREATE INDEX mail_outbox_queue ON mail_outbox (queue_id) WHERE queue_id IS NOT NULL;

CREATE TABLE mail_draft_keys (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    key TEXT NOT NULL CHECK (length(key) BETWEEN 1 AND 128),
    message_id BIGINT NOT NULL,
    created_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, key)
);

CREATE FUNCTION mail_bump_user(owner BIGINT) RETURNS VOID LANGUAGE sql AS $$
    INSERT INTO mail_change_counters (user_id, seq)
    SELECT id, 1 FROM users WHERE id = owner
    ON CONFLICT (user_id) DO UPDATE SET seq = mail_change_counters.seq + 1
$$;

CREATE FUNCTION mail_outbox_changed() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM mail_bump_user(CASE WHEN TG_OP = 'DELETE' THEN old.user_id ELSE new.user_id END);
    RETURN NULL;
END
$$;
CREATE TRIGGER mail_outbox_changed AFTER INSERT OR DELETE OR UPDATE OF state ON mail_outbox
    FOR EACH ROW EXECUTE FUNCTION mail_outbox_changed();

CREATE FUNCTION mail_delivery_changed() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM mail_bump_user(q.user_id) FROM mail_queue q WHERE q.id = new.queue_id;
    RETURN NULL;
END
$$;
CREATE TRIGGER mail_delivery_changed AFTER UPDATE OF status ON mail_queue_recipients
    FOR EACH ROW WHEN (new.status <> old.status) EXECUTE FUNCTION mail_delivery_changed();

CREATE FUNCTION plugin_work_announce_mail() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, job_key, payload, run_at, created_at)
    SELECT s.scope, s.scope, 'platform', 'published', 'mail.changed', new.user_id::text,
        jsonb_build_object('subject', jsonb_build_object('kind', 'person', 'id', new.user_id::text)),
        m.micros, m.micros
    FROM plugin_component_scopes s,
        (SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint AS micros) m
    WHERE s.active_generation > 0 AND EXISTS (SELECT 1 FROM plugin_component_subscriptions a
        WHERE a.scope = s.scope AND a.source = 'platform' AND a.name = 'mail.changed')
    ON CONFLICT (scope, tenant, plugin_id, kind, name, job_key)
        WHERE job_key IS NOT NULL AND claimed_until IS NULL AND failed_at IS NULL
        DO NOTHING;
    RETURN NULL;
END
$$;
CREATE TRIGGER mail_changes_announced AFTER INSERT OR UPDATE OF seq ON mail_change_counters
    FOR EACH ROW EXECUTE FUNCTION plugin_work_announce_mail();

SELECT mail_refresh_heads(array_agg(x.mailbox_id), array_agg(m.thread_id))
FROM mail_mailbox_messages x JOIN mail_messages m ON m.id = x.message_id;
