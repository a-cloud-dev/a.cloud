SELECT r.id, r.size, home.files + home.folders
FROM nodes r
CROSS JOIN LATERAL entries_at_home(r.owner_id) home
WHERE r.owner_id = $1 AND r.parent_id IS NULL
