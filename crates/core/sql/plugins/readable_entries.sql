WITH held AS (
    SELECT r.tenant, r.plugin_id, r.kind, r.resource_id FROM plugin_resources r
    WHERE r.owner_id = $1
    UNION
    SELECT s.tenant, s.plugin_id, s.kind, s.resource_id FROM plugin_resource_shares s
    WHERE s.everyone OR s.user_id = $1
       OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)
    UNION
    SELECT r.tenant, r.plugin_id, r.kind, r.resource_id FROM plugin_resources r
    WHERE r.plugin_id = ANY($2)
    UNION
    SELECT r.tenant, r.plugin_id, r.kind, r.resource_id FROM plugin_resources r
    WHERE r.number = ANY($3)
), collections AS (
    SELECT CASE c.kind WHEN 'addressbook' THEN 'address-book' ELSE c.kind END AS kind,
        c.id::text AS resource_id
    FROM dav_collections c
    WHERE c.owner_id = $1 OR c.id IN (
        SELECT s.collection_id FROM dav_shares s
        WHERE s.role <> 'busy' AND (s.user_id = $1
            OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)))
), wanted AS (
    SELECT e.id, e.tenant, e.plugin_id, one ->> 'kind' AS kind, one ->> 'id' AS resource_id,
        r.kind IS NOT NULL AS is_collection
    FROM plugin_search_entries e
    CROSS JOIN LATERAL jsonb_array_elements(e.about) AS one
    LEFT JOIN collections r ON r.kind = one ->> 'kind' AND r.resource_id = one ->> 'id'
    WHERE e.plugin_id IN (SELECT m.plugin_id FROM plugin_component_live_members m
          JOIN plugin_component_scopes c
              ON c.scope = m.scope AND c.active_generation = m.generation)
      AND ($4::text IS NULL OR (e.tenant = $4 AND e.plugin_id = $5))
), marked AS (
    SELECT id, is_collection OR
        bool_or(id IS NULL) OVER (PARTITION BY tenant, plugin_id, kind, resource_id) AS is_held
    FROM (
        SELECT NULL::bigint AS id, tenant, plugin_id, kind, resource_id, false AS is_collection
        FROM held
        UNION ALL
        SELECT id, tenant, plugin_id, kind, resource_id, is_collection FROM wanted
    ) AS both_sides
)
SELECT id FROM marked WHERE id IS NOT NULL GROUP BY id HAVING bool_and(is_held)
