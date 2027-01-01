link AS MATERIALIZED (
    SELECT x.node_id, x.permissions
    FROM (
        SELECT s.node_id,
               grant_bits(s.sharer_id, s.node_id, s.permissions, $2, 0) AS permissions
        FROM shares s
        JOIN users u ON u.id = {{sharer}}
        WHERE s.id = $1
          AND s.token IS NOT NULL
          AND (NOT u.is_disabled OR u.is_team OR gives_files(u.id))
          AND (s.expires_at IS NULL OR s.expires_at > $2)
          AND node_is_reachable(s.node_id)
    ) x
    WHERE x.permissions > 0
)
