WITH answered AS (
    DELETE FROM notices
    WHERE user_id = $1 AND CASE WHEN kind = 'app_password_needed' THEN message::jsonb ->> 'app' = $5 END
)
INSERT INTO app_tokens (user_id, name, token_hash, created_at, plugin_id)
VALUES ($1, $2, $3, $4, $5)
RETURNING id, name, created_at, last_used_at, last_ip, plugin_id
