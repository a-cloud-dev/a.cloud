WITH role AS (
    INSERT INTO team_folder_groups (team_id, group_id, permissions)
    VALUES ($1, $4, $5)
    ON CONFLICT (team_id, group_id) DO UPDATE SET permissions = excluded.permissions
)
INSERT INTO shares (node_id, sharer_id, group_id, permissions, created_at)
VALUES ($2, $3, $4, $5, $6)
ON CONFLICT (group_id, node_id) WHERE group_id IS NOT NULL
DO UPDATE SET permissions = excluded.permissions
