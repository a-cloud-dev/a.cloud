SELECT h.thread_id AS id, h.mailbox_id AS mailbox, m.id AS message, m.subject,
    m.from_text AS sender, m.from_address AS sender_address, m.to_text AS recipients, m.preview,
    x.keywords AS labels, h.messages, h.unread, h.is_starred,
    h.has_attachment AS has_attachments, h.is_draft, h.latest_at AS at
FROM mail_heads h
JOIN mail_messages m ON m.id = h.latest_message
JOIN LATERAL (SELECT keywords FROM mail_mailbox_messages
    WHERE message_id = h.latest_message AND mailbox_id + 0 = h.mailbox_id LIMIT 1) x ON true
WHERE h.user_id = $1 AND $2::bigint IS NULL AND h.messages > 0
    AND h.mailbox_id NOT IN (SELECT b.id FROM mail_mailboxes b
        WHERE b.user_id = $1 AND b.role IN ('junk', 'trash'))
    AND NOT EXISTS (SELECT 1 FROM mail_heads o JOIN mail_mailboxes b ON b.id = o.mailbox_id
        WHERE o.thread_id = h.thread_id AND o.messages > 0
            AND b.role IS DISTINCT FROM 'junk' AND b.role IS DISTINCT FROM 'trash'
            AND (o.latest_at, o.mailbox_id) > (h.latest_at, h.mailbox_id))
    AND (h.latest_at, h.thread_id) < ($3, $4)
    AND ($6 = '' OR h.thread_id IN (SELECT f.thread_id FROM mail_messages f
        WHERE f.user_id = $1 AND (f.subject ILIKE $6 ESCAPE '\'
            OR f.from_text ILIKE $6 ESCAPE '\' OR f.to_text ILIKE $6 ESCAPE '\')))
    AND ($7 = '' OR EXISTS (SELECT 1 FROM mail_messages t
        JOIN mail_mailbox_messages l ON l.message_id = t.id AND l.mailbox_id + 0 = h.mailbox_id
        WHERE t.thread_id = h.thread_id AND l.keywords @> ARRAY[$7]))
    AND (NOT $8 OR h.unread > 0)
    AND (NOT $9 OR h.is_starred)
ORDER BY h.latest_at DESC, h.thread_id DESC
LIMIT $5
