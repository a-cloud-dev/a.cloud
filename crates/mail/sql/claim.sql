UPDATE outgoing_messages SET state = 'sending', claimed_by = $2, claimed_until = extract(epoch FROM now())::bigint + $1, attempts = attempts + 1
WHERE id = (
    SELECT o.id FROM outgoing_messages o JOIN users u ON u.id = o.user_id
    WHERE o.state IN ('waiting', 'sending') AND o.send_at <= extract(epoch FROM now())
        AND o.claimed_until < extract(epoch FROM now())
        AND NOT u.is_disabled AND u.deleted_at IS NULL
        AND EXISTS (SELECT 1 FROM plugins p WHERE p.id = o.plugin_id AND p.enabled)
    ORDER BY o.send_at LIMIT 1 FOR UPDATE OF o SKIP LOCKED)
RETURNING id, recipients, statuses, details, content, attempts
