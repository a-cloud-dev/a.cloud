SELECT {{node}}
FROM nodes n
WHERE n.parent_id = $1 AND n.name = $2 AND n.trashed_at IS NULL
