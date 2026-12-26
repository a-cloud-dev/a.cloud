DELETE FROM shares
WHERE id IN (
    SELECT id FROM shares
    WHERE expires_at IS NOT NULL AND expires_at <= $1
    ORDER BY expires_at
    LIMIT $2
    FOR UPDATE SKIP LOCKED
)
RETURNING user_id, group_id
