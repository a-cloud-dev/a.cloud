SELECT EXISTS (
    SELECT 1
    FROM shares s
    JOIN group_members g ON g.group_id = s.group_id
    WHERE s.node_id = $2
      AND g.user_id = $1
      AND (s.expires_at IS NULL OR s.expires_at > $3)
)
