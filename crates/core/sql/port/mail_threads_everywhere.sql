WITH kept AS NOT MATERIALIZED (SELECT s.* FROM mail_heads s JOIN mail_mailboxes b ON b.id = s.mailbox_id
    WHERE s.user_id = $1 AND s.messages > 0 AND coalesce(b.role, '') NOT IN ('junk', 'trash')
), page AS (SELECT h.* FROM kept h
    WHERE $2::bigint IS NULL AND (h.latest_at, h.thread_id) < ($3, $4)
        AND NOT EXISTS (SELECT 1 FROM kept o WHERE o.thread_id = h.thread_id
            AND (o.latest_at, o.mailbox_id) > (h.latest_at, h.mailbox_id))
        AND ($6 = '' OR h.thread_id IN (SELECT f.thread_id FROM mail_messages f
            WHERE f.user_id = $1 AND (f.subject ILIKE $6 ESCAPE '\'
                OR f.from_text ILIKE $6 ESCAPE '\' OR f.to_text ILIKE $6 ESCAPE '\')))
        AND ($7 = '' OR EXISTS (SELECT 1 FROM kept s JOIN mail_messages t ON t.thread_id = s.thread_id
            JOIN mail_mailbox_messages l ON l.message_id = t.id AND l.mailbox_id + 0 = s.mailbox_id
            WHERE s.thread_id = h.thread_id AND l.keywords @> ARRAY[$7]))
        AND (NOT $8 OR EXISTS (SELECT 1 FROM kept s WHERE s.thread_id = h.thread_id AND s.unread > 0))
        AND (NOT $9 OR EXISTS (SELECT 1 FROM kept s WHERE s.thread_id = h.thread_id AND s.is_starred))
    ORDER BY h.latest_at DESC, h.thread_id DESC LIMIT $5
)
SELECT h.thread_id AS id, h.mailbox_id AS mailbox, m.id AS message, m.subject,
    m.from_text AS sender, m.from_address AS sender_address, m.to_text AS recipients, m.preview,
    x.keywords AS labels, a.*, h.is_draft, h.latest_at AS at
FROM page h JOIN mail_messages m ON m.id = h.latest_message
JOIN LATERAL (SELECT keywords FROM mail_mailbox_messages
    WHERE message_id = h.latest_message AND mailbox_id + 0 = h.mailbox_id LIMIT 1) x ON true
JOIN LATERAL (SELECT sum(s.messages)::bigint AS messages, sum(s.unread)::bigint AS unread,
    bool_or(s.is_starred) AS is_starred, bool_or(s.has_attachment) AS has_attachments
    FROM kept s WHERE s.thread_id = h.thread_id) a ON true
ORDER BY h.latest_at DESC, h.thread_id DESC
