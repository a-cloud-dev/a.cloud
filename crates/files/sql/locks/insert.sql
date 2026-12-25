INSERT INTO node_locks
    (node_id, owner_id, token, is_exclusive, is_infinite, owner_info, timeout, created_at, expires_at)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8 + $7)
RETURNING node_id, owner_id, token, is_exclusive, is_infinite, owner_info, timeout, expires_at
