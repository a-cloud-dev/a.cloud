SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND NOT is_disabled AND NOT is_team)
