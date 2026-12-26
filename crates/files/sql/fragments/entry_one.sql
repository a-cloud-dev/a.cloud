{{entry}},
EXISTS (SELECT 1 FROM stars st WHERE st.user_id = $1 AND st.node_id = n.id) AS is_starred
