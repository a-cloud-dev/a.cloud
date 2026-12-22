WITH noted AS (
    INSERT INTO plugin_component_denials AS d (scope, consumer, interface_id, noted_at)
    SELECT $1, $2, $3, $4
    WHERE EXISTS (SELECT 1 FROM plugin_component_scopes WHERE scope = $1)
      AND EXISTS (
          SELECT 1 FROM plugin_component_imports
          WHERE plugin_id = $2 AND interface_id = $3)
    ON CONFLICT (scope, consumer, interface_id) DO UPDATE SET noted_at = excluded.noted_at
        WHERE d.noted_at <= excluded.noted_at - $5
    RETURNING 1
)
INSERT INTO audit_events
    (at, actor_id, actor_name, action, outcome, object_type, object_id, object_label,
     ip, user_agent, details)
SELECT $4, NULL, '', 'component.deny_hop', 'fail', 'component', $2, $2, '', '',
       jsonb_build_object('scope', $1::text, 'interface', $3::text, 'generation', $6::text)
FROM noted
