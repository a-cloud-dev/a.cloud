UPDATE shares
SET permissions = COALESCE($2, permissions),
    expires_at = CASE WHEN $3 THEN $4 ELSE expires_at END,
    password = CASE WHEN $5 THEN $6 ELSE password END
WHERE id = ANY($1)
