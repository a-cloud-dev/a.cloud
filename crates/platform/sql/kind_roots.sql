SELECT n.id, n.is_dir, n.etag FROM nodes n
WHERE n.id IN (
        SELECT home.id FROM nodes home WHERE home.owner_id = $1 AND home.parent_id IS NULL
        UNION
        SELECT s.node_id FROM shares s
        WHERE $2 AND (s.expires_at IS NULL OR s.expires_at > $3)
            AND (s.user_id = $1
                OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
    )
    AND (n.is_dir OR mime_of_kinds(n.mime, $4))
    AND (n.owner_id = $1 OR share_bits($1, n.id, $3) & 1 = 1)
    AND NOT (receives_files($1) AND waits_for($1, n.id))
    AND node_is_reachable(n.id)
ORDER BY n.id
