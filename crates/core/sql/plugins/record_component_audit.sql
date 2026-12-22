INSERT INTO audit_events
    (at, actor_id, actor_name, action, outcome, object_type, object_id, object_label,
     ip, user_agent, details)
VALUES ($1, $2, COALESCE((SELECT username FROM users WHERE id = $2), ''), $3, $4,
        'component', $5, $5, '', '', $6)
