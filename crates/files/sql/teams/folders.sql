SELECT
    tf.id, tf.name, tf.node_id, tf.account_id, tf.created_at, tf.deleted_at,
    COALESCE((SELECT r.size FROM nodes r WHERE r.owner_id = tf.account_id AND r.parent_id IS NULL), 0) AS used,
    COALESCE((SELECT sum(t.size) FROM nodes t
              WHERE t.owner_id = tf.account_id AND t.trashed_at IS NOT NULL AND NOT EXISTS (SELECT FROM waiting_folders(tf.account_id) w WHERE w.id = t.parent_id) AND t.id <> tf.node_id), 0)::bigint AS trashed,
    COALESCE(f.version_bytes, 0) AS versions,
    u.quota_bytes AS quota
FROM team_folders tf
JOIN users u ON u.id = tf.account_id
LEFT JOIN file_counts f ON f.owner_id = tf.account_id
WHERE $1::bigint IS NULL OR tf.id = $1
ORDER BY lower(tf.name), tf.id
