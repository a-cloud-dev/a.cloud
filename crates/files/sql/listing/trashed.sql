WITH team AS MATERIALIZED (
    SELECT tf.account_id, share_bits($1, tf.node_id, $2) AS bits
    FROM team_folders tf
    WHERE tf.deleted_at IS NULL
      AND tf.account_id <> $1
      AND EXISTS (SELECT 1 FROM nodes t WHERE t.owner_id = tf.account_id AND t.trashed_at IS NOT NULL)
)
SELECT
    {{entry_many}},
    31 AS permissions,
    FALSE AS is_mount
FROM nodes n
JOIN users o ON o.id = n.owner_id
WHERE n.owner_id = $1 AND NOT {{hidden}} AND n.trashed_at IS NOT NULL

UNION ALL

SELECT
    {{entry_many}},
    team.bits AS permissions,
    FALSE AS is_mount
FROM team
JOIN nodes n ON n.owner_id = team.account_id AND n.trashed_at IS NOT NULL
JOIN users o ON o.id = n.owner_id
WHERE team.bits & 8 = 8 AND NOT (receives_files(team.account_id) AND waits_for(team.account_id, n.id))

ORDER BY trashed_at DESC, id DESC
