SELECT
    {{entry_one}},
    {{held}} AS permissions,
    {{is_mount}} AS is_mount
FROM nodes n
JOIN users o ON o.id = {{shown_owner}}
WHERE n.id = ANY($3)
