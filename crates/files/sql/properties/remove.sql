DELETE FROM node_properties
WHERE user_id = $1 AND node_id = $2 AND namespace = $3 AND name = $4
