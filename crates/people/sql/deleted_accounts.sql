SELECT u.*, u.deleted_at AS left_at, coalesce(r.size, 0) AS bytes, home.files, home.folders
FROM users u
LEFT JOIN nodes r ON r.owner_id = u.id AND r.parent_id IS NULL
CROSS JOIN LATERAL entries_at_home(u.id) home
WHERE u.deleted_at IS NOT NULL AND NOT u.is_team
ORDER BY u.deleted_at DESC, u.id
