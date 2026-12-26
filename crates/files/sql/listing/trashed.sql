SELECT
    {{entry_many}},
    31 AS permissions,
    FALSE AS is_mount
FROM nodes n
JOIN users o ON o.id = n.owner_id
WHERE n.owner_id = $1 AND n.trashed_at IS NOT NULL

UNION ALL

SELECT
    {{entry_many}},
    b.bits AS permissions,
    FALSE AS is_mount
FROM team_folders tf
JOIN nodes n ON n.owner_id = tf.account_id AND n.trashed_at IS NOT NULL
JOIN users o ON o.id = n.owner_id
CROSS JOIN LATERAL (SELECT share_bits($1, tf.node_id, $2) AS bits) b
WHERE tf.deleted_at IS NULL AND b.bits & 8 = 8 AND tf.account_id <> $1

ORDER BY trashed_at DESC, id DESC
