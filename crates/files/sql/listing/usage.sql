SELECT
    u.id,
    COALESCE((SELECT r.size FROM nodes r WHERE r.owner_id = u.id AND r.parent_id IS NULL), 0) AS used,
    COALESCE((SELECT sum(t.size) FROM nodes t WHERE t.owner_id = u.id AND t.trashed_at IS NOT NULL AND NOT EXISTS (SELECT FROM waiting_folders(u.id) w WHERE w.id = t.parent_id)), 0)::bigint AS trashed,
    COALESCE(f.version_bytes, 0) AS versions,
    u.quota_bytes AS quota
FROM users u
LEFT JOIN file_counts f ON f.owner_id = u.id
WHERE u.id = ANY($1)
