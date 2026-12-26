SELECT
    CASE WHEN n.owner_id = $1 THEN 31 ELSE share_bits($1, n.id, $2) END AS bits,
    COALESCE((SELECT r.size FROM nodes r WHERE r.owner_id = n.owner_id AND r.parent_id IS NULL), 0) AS used,
    COALESCE((SELECT sum(t.size) FROM nodes t WHERE t.owner_id = n.owner_id AND t.trashed_at IS NOT NULL), 0)::bigint AS trashed,
    u.quota_bytes AS quota
FROM nodes n
JOIN users u ON u.id = n.owner_id
WHERE n.id = $3
