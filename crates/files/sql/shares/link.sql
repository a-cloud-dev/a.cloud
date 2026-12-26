SELECT
    {{share}},
    s.password,
    CASE WHEN n.owner_id = s.sharer_id THEN 31 ELSE share_bits(s.sharer_id, n.id, $2) END AS held
FROM {{shares}}
WHERE s.token = $1
  AND (NOT sharer.is_disabled OR sharer.is_team)
  AND (s.expires_at IS NULL OR s.expires_at > $2)
  AND node_is_reachable(s.node_id)
  AND grant_bits(s.sharer_id, s.node_id, s.permissions, $2, 0) > 0
