UPDATE mail_outbox SET state = 'sending', claimed_until = $2, attempts = attempts + 1
WHERE id IN (
    SELECT o.id FROM mail_outbox o JOIN users u ON u.id = o.user_id
    WHERE o.state IN ('waiting', 'sending') AND o.send_at <= $1 AND o.claimed_until < $1
        AND NOT u.is_disabled AND u.deleted_at IS NULL
    ORDER BY o.send_at LIMIT $3 FOR UPDATE OF o SKIP LOCKED)
RETURNING id, user_id, draft_message, envelope_from, recipients, message_id, stored, delivered,
    attempts
