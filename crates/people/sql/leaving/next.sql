SELECT l.account, l.begun_by, l.begun_by_name, l.failures, u.is_team, u.username, u.display_name,
    l.to_user, l.to_team, l.receiver, l.folder, l.earlier,
    coalesce(tf.id, u.id) AS object, coalesce(tf.name, u.username) AS name
FROM accounts_leaving l
JOIN users u ON u.id = l.account
LEFT JOIN team_folders tf ON tf.account_id = l.account
WHERE l.due_at <= $1 AND ($2::bigint IS NULL OR l.account = $2)
ORDER BY l.begun_at, l.account
LIMIT 1
FOR UPDATE OF l SKIP LOCKED
