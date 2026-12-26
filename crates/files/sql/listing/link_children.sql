WITH RECURSIVE
{{live_link}},
{{below_link}}
SELECT
    {{link_entry}},
    inside.permissions
FROM inside
JOIN nodes n ON n.parent_id = inside.id AND n.trashed_at IS NULL
JOIN users o ON o.id = n.owner_id
ORDER BY n.name COLLATE "C"
