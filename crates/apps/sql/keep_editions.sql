INSERT INTO plugin_component_earlier_editions
    (scope, plugin_id, digest, replaced_by, replaced_at, plugin_epoch, authority_epoch)
SELECT scope, plugin_id, digest, $3, $4, plugin_epoch, authority_epoch
FROM plugin_component_members
WHERE scope = $1 AND generation = $2 AND plugin_id = ANY($5)
ON CONFLICT (scope, plugin_id, digest) DO UPDATE SET
    replaced_by = EXCLUDED.replaced_by, replaced_at = EXCLUDED.replaced_at,
    plugin_epoch = EXCLUDED.plugin_epoch, authority_epoch = EXCLUDED.authority_epoch
