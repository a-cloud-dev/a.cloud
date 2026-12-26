my AS (
    SELECT s.node_id, s.permissions, s.id AS share_id, s.sharer_id
    FROM shares s
    WHERE s.user_id = $1 AND (s.expires_at IS NULL OR s.expires_at > $2)
    UNION ALL
    SELECT s.node_id, s.permissions, s.id, s.sharer_id
    FROM group_members g
    JOIN shares s ON s.group_id = g.group_id
    WHERE g.user_id = $1 AND (s.expires_at IS NULL OR s.expires_at > $2)
)
