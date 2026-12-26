SELECT a.id, a.actor_id, u.display_name AS actor, a.kind, a.detail, a.created_at
FROM file_activity a
LEFT JOIN users u ON u.id = a.actor_id
WHERE a.node_id = $1
ORDER BY a.id DESC
LIMIT $2
