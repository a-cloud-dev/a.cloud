DELETE FROM users
WHERE id = $1
  AND NOT is_team
  AND (NOT $2 OR deleted_at IS NOT NULL)
  AND ($3::bigint IS NULL OR deleted_at < $3)
RETURNING username
