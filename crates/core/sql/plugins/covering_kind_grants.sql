WITH asked AS (
    SELECT * FROM unnest($1::bigint[], $2::text[], $3::text[], $4::bigint[])
        WITH ORDINALITY AS a (node, tenant, plugin, acting, place)
),
apps AS MATERIALIZED (
    SELECT named.plugin, kinds_permitted_to(named.plugin) AS permitted
    FROM (SELECT DISTINCT plugin FROM asked) AS named
),
granted AS (
    SELECT a.*, k.given_at, k.with_shared, k.kinds, apps.permitted
    FROM asked a
    JOIN apps ON apps.plugin = a.plugin
    JOIN plugin_kind_grants k
        ON (k.tenant, k.plugin_id, k.person_id) = (a.tenant, a.plugin, a.acting)
        AND k.given_at IS NOT NULL
    JOIN users u ON u.id = a.acting AND NOT u.is_disabled
)
SELECT g.place, g.acting AS grantor, false AS can_write, g.given_at, false AS is_dir,
    g.acting AS viewer, held.bits AS given_bits, held.bits AS grantor_bits,
    held.bits AS viewer_bits
FROM granted g
JOIN nodes n ON n.id = g.node AND NOT n.is_dir AND node_is_reachable(n.id)
    AND mime_of_kinds(n.mime, g.kinds) AND mime_of_kinds(n.mime, g.permitted)
CROSS JOIN LATERAL (
    SELECT CASE WHEN owns(g.acting, n.id, n.owner_id) THEN 31
        ELSE share_bits(g.acting, n.id, $5) END AS bits
) AS held
WHERE owns(g.acting, n.id, n.owner_id) OR g.with_shared
