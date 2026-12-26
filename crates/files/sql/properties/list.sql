SELECT node_id, namespace, name, value
FROM node_properties
WHERE user_id = $1 AND node_id = ANY($2)
ORDER BY node_id, namespace, name
