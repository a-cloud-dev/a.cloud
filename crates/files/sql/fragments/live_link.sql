link AS MATERIALIZED (
    SELECT x.node_id, x.permissions
    FROM (
        SELECT sh.node_id,
               grant_bits(sh.sharer_id, sh.node_id, sh.permissions, $2, 0) AS permissions
        FROM shares sh
        JOIN users u ON u.id = sh.sharer_id
        WHERE sh.id = $1
          AND sh.token IS NOT NULL
          AND (NOT u.is_disabled OR u.is_team OR gives_files(u.id))
          AND (sh.expires_at IS NULL OR sh.expires_at > $2)
          AND node_is_reachable(sh.node_id)
    ) x
    WHERE x.permissions > 0
)
