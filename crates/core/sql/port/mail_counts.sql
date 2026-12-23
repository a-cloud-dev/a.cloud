SELECT b.id, b.name, b.role,
    (SELECT count(*) FROM mail_mailbox_messages x WHERE x.mailbox_id = b.id),
    (SELECT count(*) FROM mail_mailbox_messages x WHERE x.mailbox_id = b.id AND NOT x.is_seen)
FROM mail_mailboxes b
WHERE b.user_id = $1
ORDER BY b.name
