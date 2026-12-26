WITH added AS (
    INSERT INTO plugin_component_approvals
        (scope, consumer, consumer_digest, interface_id, provider, provider_digest, serial)
    SELECT s.scope, i.plugin_id, i.digest, i.interface_id, p.plugin_id, p.digest,
           s.approval_serial + 1
    FROM plugin_component_scopes s, plugin_component_imports i, plugin_component_artifacts p
    WHERE s.scope = $1
      AND (i.plugin_id, i.digest, i.interface_id) = ($2, $3, $4)
      AND (p.plugin_id, p.digest) = ($5, $6) AND i.plugin_id <> p.plugin_id
    ON CONFLICT DO NOTHING
    RETURNING serial
)
UPDATE plugin_component_scopes s SET approval_serial = added.serial
FROM added WHERE s.scope = $1
