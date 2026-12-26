(s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
AND (s.expires_at IS NULL OR s.expires_at > $2)
