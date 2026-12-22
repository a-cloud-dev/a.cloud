SELECT m.id, m.thread_id AS thread, p.mailboxes, m.subject, m.from_text AS sender,
    m.from_address AS sender_address, m.to_text AS recipients, m.cc_text AS copies, p.labels,
    p.is_read, p.is_starred, p.is_draft, p.is_answered, m.preview,
    m.has_attachment AS has_attachments, m.size, m.internal_date AS at
FROM mail_messages m
JOIN LATERAL (
    SELECT array_agg(x.mailbox_id ORDER BY x.mailbox_id) AS mailboxes,
        ARRAY(SELECT DISTINCT k FROM mail_mailbox_messages l, unnest(l.keywords) k
            WHERE l.message_id = m.id ORDER BY k) AS labels,
        bool_and(x.is_seen) AS is_read, bool_or(x.is_flagged) AS is_starred,
        bool_or(x.is_draft) AS is_draft, bool_or(x.is_answered) AS is_answered
    FROM mail_mailbox_messages x WHERE x.message_id = m.id
    HAVING count(*) > 0
) p ON true
WHERE m.user_id = $1 AND m.thread_id = ANY($2)
ORDER BY m.thread_id, m.internal_date, m.id
LIMIT $3
