WITH RECURSIVE up AS (
    SELECT a.*, n.id, n.parent_id, n.is_dir
    FROM unnest($1::bigint[], $2::text[], $3::text[], $4::bigint[])
        WITH ORDINALITY AS a (node, tenant, plugin, acting, place)
    JOIN nodes n ON n.id = a.node AND node_is_reachable(n.id)
    UNION ALL
    SELECT up.node, up.tenant, up.plugin, up.acting, up.place, n.id, n.parent_id, n.is_dir
    FROM up JOIN nodes n ON n.id = up.parent_id
)
SELECT up.place, g.person_id AS grantor, g.can_write, g.given_at, n.is_dir,
    coalesce(up.acting, g.person_id) AS viewer,
    CASE WHEN owns(g.person_id, of.id, of.owner_id) THEN 31
        ELSE share_bits(g.person_id, of.id, $5) END AS given_bits,
    CASE WHEN owns(g.person_id, n.id, n.owner_id) THEN 31
        ELSE share_bits(g.person_id, n.id, $5) END AS grantor_bits,
    CASE WHEN owns(coalesce(up.acting, g.person_id), n.id, n.owner_id) THEN 31
        ELSE share_bits(coalesce(up.acting, g.person_id), n.id, $5) END AS viewer_bits
FROM up
JOIN plugin_file_grants g ON (g.node_id, g.tenant, g.plugin_id) = (up.id, up.tenant, up.plugin)
JOIN users u ON u.id = g.person_id AND NOT u.is_disabled
JOIN nodes of ON of.id = g.node_id
JOIN nodes n ON n.id = up.node
WHERE up.is_dir OR up.acting IS NOT NULL
ORDER BY up.place, g.can_write DESC, g.given_at
