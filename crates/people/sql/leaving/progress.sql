SELECT l.account, greatest(l.entries - 1, 0) AS all,
    greatest(l.entries - greatest(coalesce(f.nodes, 0), 1), 0) AS done,
    l.failures, l.due_at
FROM accounts_leaving l
LEFT JOIN file_counts f ON f.owner_id = l.account
WHERE l.account = ANY($1)
