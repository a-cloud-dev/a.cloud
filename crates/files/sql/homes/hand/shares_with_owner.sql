DELETE FROM shares s
USING nodes n
WHERE s.user_id = $1 AND n.id = s.node_id AND n.owner_id = $1
