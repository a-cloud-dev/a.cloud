SELECT r.id, r.size, (SELECT count(*) FROM nodes n WHERE n.owner_id = $1 AND n.parent_id IS NOT NULL)
FROM nodes r
WHERE r.owner_id = $1 AND r.parent_id IS NULL
