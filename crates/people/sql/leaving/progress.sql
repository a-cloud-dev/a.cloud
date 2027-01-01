SELECT l.account, greatest(l.entries - own.entries, 0) AS all,
    greatest(l.entries - greatest(coalesce(f.nodes, 0), own.entries), 0) AS done,
    l.failures, l.due_at, l.to_user, l.to_team,
    coalesce(t.name, r.display_name) AS receiver_name,
    receiver_is_gone(l.account) AS is_receiver_gone,
    keeps_failing(l.account, $2) AS keeps_failing
FROM accounts_leaving l
CROSS JOIN LATERAL (SELECT CASE WHEN l.folder IS NULL THEN 1 ELSE 2 END AS entries) own
LEFT JOIN file_counts f ON f.owner_id = l.account
LEFT JOIN users r ON r.id = l.to_user
LEFT JOIN team_folders t ON t.id = l.to_team
WHERE l.account = ANY($1)
