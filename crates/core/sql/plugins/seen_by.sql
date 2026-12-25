SELECT u.id AS person,
    ARRAY(SELECT group_id FROM group_members WHERE user_id = u.id) AS groups,
    (SELECT coalesce(declared ->> 'to_see',
            CASE WHEN declared -> 'actions' ? 'view' THEN 'view' END)
        FROM plugin_component_live_members m
        JOIN plugin_component_scopes c ON c.scope = m.scope AND c.active_generation = m.generation,
            jsonb_array_elements(coalesce(m.manifest_json -> 'resources', '[]')) AS declared
        WHERE m.plugin_id = r.plugin_id AND declared ->> 'kind' = r.kind
        LIMIT 1) AS sees,
    r.number, coalesce(r.owner_id = u.id, false) AS is_owner,
    ARRAY(SELECT DISTINCT unnest(s.actions) FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = u.id
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = u.id))
    ) AS actions
FROM plugin_resources r JOIN users u ON u.id = ANY($5) AND NOT u.is_disabled
WHERE r.tenant = $1 AND r.plugin_id = $2 AND r.kind = $3 AND r.resource_id = $4
