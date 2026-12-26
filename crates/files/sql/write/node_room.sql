SELECT COALESCE(f.nodes, 0), COALESCE(u.max_nodes, $2)
FROM users u
LEFT JOIN file_counts f ON f.owner_id = u.id
WHERE u.id = $1
