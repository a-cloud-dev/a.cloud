{{entry}},
n.id IN (SELECT node_id FROM stars WHERE user_id = $1) AS is_starred
