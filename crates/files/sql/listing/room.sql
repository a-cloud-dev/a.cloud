SELECT
    {{held}} AS bits,
    COALESCE((SELECT r.size FROM nodes r WHERE r.owner_id = n.owner_id AND r.parent_id IS NULL), 0) AS used,
    COALESCE((SELECT sum(t.size) FROM nodes t WHERE t.owner_id = n.owner_id AND t.trashed_at IS NOT NULL AND NOT (receives_files(n.owner_id) AND waits_for(n.owner_id, t.id))), 0)::bigint AS trashed,
    u.quota_bytes AS quota
FROM nodes n
JOIN users u ON u.id = n.owner_id
WHERE n.id = $3
