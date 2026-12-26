WITH RECURSIVE
{{live_link}},
{{below_link}}
SELECT
    {{link_entry}},
    inside.permissions
FROM inside
JOIN nodes n ON n.id = inside.id
JOIN users o ON o.id = n.owner_id
