SELECT r.tenant, r.plugin_id AS plugin, r.kind, r.resource_id AS id, u.id AS person,
    ARRAY(SELECT group_id FROM group_members WHERE user_id = u.id) AS groups,
    r.number, coalesce(r.owner_id = u.id, false) AS is_owner,
    ARRAY(SELECT DISTINCT unnest(s.actions) FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = u.id
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = u.id))
    ) AS actions
FROM plugin_resources r JOIN users u ON u.id = ANY($5) AND NOT u.is_disabled
WHERE (r.tenant, r.plugin_id, r.kind, r.resource_id)
    IN (SELECT * FROM unnest($1::text[], $2::text[], $3::text[], $4::text[]))
