(
    SELECT n.id FROM nodes n
    WHERE n.owner_id = $1 AND n.id < $2 AND NOT n.is_dir AND n.trashed_at IS NULL AND n.mime > ''
        AND n.parent_id NOT IN (SELECT w.id FROM waiting_folders($1) w)
        AND mime_of_kinds(n.mime, $3)
    ORDER BY n.id DESC LIMIT $5
)
UNION
(
    WITH RECURSIVE below (id) AS (
        SELECT s.node_id FROM shares s
        WHERE $4 AND (s.expires_at IS NULL OR s.expires_at > $6)
            AND (s.user_id = $1
                OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
        UNION
        SELECT n.id FROM nodes n JOIN below b ON n.parent_id = b.id WHERE n.trashed_at IS NULL
    )
    SELECT n.id FROM below JOIN nodes n USING (id)
    WHERE n.id < $2 AND NOT n.is_dir AND n.trashed_at IS NULL AND mime_of_kinds(n.mime, $3)
    ORDER BY n.id DESC LIMIT $5
)
ORDER BY id DESC LIMIT $5
