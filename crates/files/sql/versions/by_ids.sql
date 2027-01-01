SELECT * FROM (
    SELECT v.id, v.node_id, v.blob, v.size, v.mtime,
        CASE WHEN owns($2, n.id, n.owner_id) THEN 31 ELSE share_bits($2, n.id, $3) END AS held
    FROM versions v
    JOIN nodes n ON n.id = v.node_id
    WHERE v.id = ANY($1)
) seen
WHERE held <> 0
ORDER BY id DESC
