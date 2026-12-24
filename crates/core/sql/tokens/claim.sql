UPDATE app_tokens t SET last_used_at = $3, last_ip = $4
FROM users u
WHERE t.token_hash = $1 AND u.id = t.user_id AND NOT u.is_disabled
  AND (lower(u.username) = lower($2) OR (u.email_confirmed AND lower(u.email) = lower($2)))
  AND t.plugin_id IS NOT DISTINCT FROM $5
RETURNING u.*, t.id AS token_id
