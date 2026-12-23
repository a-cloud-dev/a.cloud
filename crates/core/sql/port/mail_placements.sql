SELECT x.mailbox_id, x.uid
FROM mail_messages m
JOIN mail_mailbox_messages x ON x.message_id = m.id
WHERE m.id IN (
        SELECT id FROM mail_messages WHERE user_id = $1 AND thread_id = ANY($2)
        UNION ALL
        SELECT id FROM mail_messages WHERE user_id = $1 AND id = ANY($3))
    AND ($4::bigint IS NULL OR x.mailbox_id = $4)
ORDER BY x.mailbox_id, x.uid
LIMIT $5
