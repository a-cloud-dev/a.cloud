INSERT INTO node_properties (user_id, node_id, namespace, name, value)
VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (user_id, node_id, namespace, name) DO UPDATE SET value = excluded.value
