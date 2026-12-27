WITH role AS (
    DELETE FROM team_folder_groups WHERE team_id = $1 AND group_id = $3
)
DELETE FROM shares WHERE node_id = $2 AND group_id = $3
