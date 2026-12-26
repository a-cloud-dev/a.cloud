SELECT share_bits($1, tf.node_id, $2)
FROM team_folders tf
WHERE tf.account_id = $3 AND tf.deleted_at IS NULL
