SELECT
    {{entry}},
    TRUE AS is_starred,
    a.bits AS permissions,
    {{is_mount}} AS is_mount
FROM stars st
JOIN nodes n ON n.id = st.node_id
JOIN users o ON o.id = {{shown_owner}}
CROSS JOIN LATERAL (
    SELECT CASE
        WHEN owns($1, n.id, n.owner_id) THEN CASE WHEN node_is_reachable(n.id) THEN 31 ELSE 0 END
        ELSE share_bits($1, n.id, $2)
    END AS bits
) a
WHERE st.user_id = $1 AND a.bits > 0
ORDER BY n.name, n.id
