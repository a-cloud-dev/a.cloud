{{node}},
CASE WHEN o.is_team THEN o.display_name ELSE o.username END AS owner_username,
o.display_name AS owner_name,
n.modified_by,
(SELECT mu.username FROM users mu WHERE mu.id = n.modified_by) AS modified_by_username,
(SELECT mu.display_name FROM users mu WHERE mu.id = n.modified_by) AS modified_by_name,
COALESCE((SELECT TRUE FROM shares sh WHERE sh.node_id = n.id LIMIT 1), FALSE) AS is_shared,
EXISTS (SELECT 1 FROM node_previews pv WHERE pv.node_id = n.id AND pv.version = n.etag) AS has_preview,
(SELECT tf.id FROM team_folders tf WHERE tf.node_id = n.id) AS team_id
