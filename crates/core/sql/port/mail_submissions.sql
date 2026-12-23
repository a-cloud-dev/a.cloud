SELECT o.id, o.state, o.send_at, o.subject,
    ARRAY(SELECT a FROM unnest(o.recipients) WITH ORDINALITY u(a, n) ORDER BY n) AS addresses,
    ARRAY(SELECT CASE
            WHEN a = ANY(o.refused) THEN 'failed'
            WHEN r.status IS NOT NULL THEN r.status
            WHEN o.state = 'sent' THEN 'delivered'
            WHEN o.state = 'failed' THEN 'failed'
            ELSE 'pending' END
        FROM unnest(o.recipients) WITH ORDINALITY u(a, n)
        LEFT JOIN mail_queue_recipients r ON r.queue_id = o.queue_id AND r.address = a
        ORDER BY n) AS statuses,
    ARRAY(SELECT coalesce(r.last_error, '')
        FROM unnest(o.recipients) WITH ORDINALITY u(a, n)
        LEFT JOIN mail_queue_recipients r ON r.queue_id = o.queue_id AND r.address = a
        ORDER BY n) AS details,
    o.error, o.draft_message AS draft
FROM mail_outbox o
WHERE o.user_id = $1 AND (o.id = ANY($2)
    OR cardinality($2) = 0 AND o.id IN (SELECT id FROM mail_outbox
        WHERE user_id = $1 ORDER BY id DESC LIMIT 50))
ORDER BY o.id DESC
