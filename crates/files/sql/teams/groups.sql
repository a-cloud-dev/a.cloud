SELECT tg.team_id, tg.group_id, g.name, tg.permissions
FROM team_folder_groups tg
JOIN groups g ON g.id = tg.group_id
WHERE $1::bigint IS NULL OR tg.team_id = $1
ORDER BY lower(g.name)
