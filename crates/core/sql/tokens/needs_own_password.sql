INSERT INTO notices (user_id, kind, message, created_at)
SELECT u.id, 'app_password_needed',
       jsonb_build_object(
           'app', p.id,
           'en', COALESCE(p.manifest_json -> 'names' ->> 'en', p.manifest_json ->> 'name', p.id),
           'de', COALESCE(p.manifest_json -> 'names' ->> 'de', p.manifest_json ->> 'name', p.id)
       )::text,
       $4
FROM app_tokens t
JOIN users u ON u.id = t.user_id
CROSS JOIN plugins p
WHERE t.token_hash = $1 AND NOT u.is_disabled AND p.id = $3
  AND (lower(u.username) = lower($2) OR (u.email_confirmed AND lower(u.email) = lower($2)))
  AND t.plugin_id IS DISTINCT FROM $3
  AND NOT EXISTS (
      SELECT 1 FROM notices n
      WHERE n.user_id = u.id AND n.kind = 'app_password_needed'
        AND CASE WHEN n.kind = 'app_password_needed' THEN n.message::jsonb ->> 'app' = p.id END AND n.created_at > $4 - 86400
  )
ON CONFLICT DO NOTHING
