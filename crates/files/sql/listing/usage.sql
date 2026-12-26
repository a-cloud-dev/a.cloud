SELECT
    u.id,
    COALESCE((SELECT r.size FROM nodes r WHERE r.owner_id = u.id AND r.parent_id IS NULL), 0) AS used,
    COALESCE((SELECT sum(t.size) FROM nodes t WHERE t.owner_id = u.id AND t.trashed_at IS NOT NULL), 0)::bigint AS trashed,
    u.version_bytes AS versions,
    u.quota_bytes AS quota
FROM users u
WHERE u.id = ANY($1)
