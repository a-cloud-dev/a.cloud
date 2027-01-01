SELECT u.*, u.deleted_at AS left_at, coalesce(r.size, 0) AS bytes,
    (SELECT count(*) FROM nodes n WHERE n.owner_id = u.id AND NOT n.is_dir) AS files,
    (SELECT count(*) FROM nodes n WHERE n.owner_id = u.id AND n.is_dir AND n.parent_id IS NOT NULL)
        AS folders
FROM users u
LEFT JOIN nodes r ON r.owner_id = u.id AND r.parent_id IS NULL
WHERE u.deleted_at IS NOT NULL AND NOT u.is_team
ORDER BY u.deleted_at DESC, u.id
