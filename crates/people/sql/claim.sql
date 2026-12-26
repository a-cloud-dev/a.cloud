UPDATE app_tokens t SET last_used_at = $3, last_ip = $4
FROM users u
WHERE t.token_hash = $1 AND u.id = t.user_id AND NOT u.is_disabled
  AND u.id = (
      SELECT id FROM users
      WHERE (email_confirmed AND lower(email) = lower($2)) OR lower(username) = lower($2)
      ORDER BY (email_confirmed AND lower(email) = lower($2)) DESC NULLS LAST LIMIT 1)
  AND (t.plugin_id IS NOT DISTINCT FROM $5 OR ($6 AND t.plugin_id IS NULL))
RETURNING u.*, t.id AS token_id
