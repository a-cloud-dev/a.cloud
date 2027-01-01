SELECT id FROM (
    (SELECT id FROM nodes WHERE owner_id = $1 AND NOT is_dir AND trashed_at IS NULL LIMIT $3)
    UNION ALL
    (SELECT id FROM nodes WHERE owner_id = $1 AND NOT is_dir AND trashed_at IS NOT NULL LIMIT $3)
    UNION ALL
    (SELECT id FROM nodes WHERE owner_id = $1 AND is_dir AND parent_id IS NOT NULL AND id <> $2 LIMIT $3)
) left_over
LIMIT $3
