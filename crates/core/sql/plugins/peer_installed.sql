SELECT COALESCE(m.manifest_json -> 'peers' -> 'optional' ? $5, false)
           OR COALESCE(m.manifest_json -> 'peers' -> 'listens' ? $5, false) AS is_named,
       EXISTS (
           SELECT 1
           FROM plugin_component_live_members other
           WHERE (other.scope, other.generation, other.plugin_id) = (m.scope, m.generation, $5)
       ) AS is_installed
FROM plugin_component_live_members m
WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
