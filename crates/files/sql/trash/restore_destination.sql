SELECT COALESCE(
    (SELECT p.id FROM nodes p WHERE p.id = $1 AND node_is_reachable(p.id)),
    (SELECT tf.node_id FROM team_folders tf WHERE tf.account_id = $2 AND tf.deleted_at IS NULL),
    (SELECT r.id FROM nodes r WHERE r.owner_id = $2 AND r.parent_id IS NULL)
)
