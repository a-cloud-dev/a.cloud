SELECT node_count, COALESCE(max_nodes, $2) FROM users WHERE id = $1
