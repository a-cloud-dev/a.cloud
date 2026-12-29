EXISTS (SELECT 1 FROM plugin_resource_shares s
    WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
          = (r.tenant, r.plugin_id, r.kind, r.resource_id)
      AND 'share' = ANY (s.actions)
      AND (s.everyone OR s.user_id IS NOT NULL
           OR EXISTS (SELECT 1 FROM group_members m WHERE m.group_id = s.group_id)))
