DELETE FROM stars WHERE user_id = $1 AND node_id = ANY(ARRAY(
    SELECT node_id FROM stars WHERE user_id = $1 LIMIT $2))
