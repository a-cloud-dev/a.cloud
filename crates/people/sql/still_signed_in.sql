SELECT u.* FROM users u
WHERE u.id = $1 AND NOT u.is_disabled
  AND u.id = (
      SELECT id FROM users
      WHERE (email_confirmed AND lower(email) = lower($2)) OR lower(username) = lower($2)
      ORDER BY (email_confirmed AND lower(email) = lower($2)) DESC NULLS LAST LIMIT 1)
  AND CASE WHEN $3::bigint IS NULL
      THEN u.password = $4 AND NOT u.is_team
      ELSE EXISTS (
          SELECT 1 FROM app_tokens t
          WHERE t.id = $3 AND t.user_id = u.id AND t.plugin_id IS NULL)
      END
