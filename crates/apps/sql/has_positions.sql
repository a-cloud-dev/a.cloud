SELECT EXISTS (
    SELECT 1 FROM plugin_component_scopes s
    JOIN plugin_component_live_members m ON (m.scope, m.generation) = (s.scope, s.active_generation)
    JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
    WHERE s.scope = $1 AND g.capability = 'acloud:platform/profiles' AND g.resource = ''
      AND m.manifest_json -> 'capabilities' -> 'scopes' ? g.capability)
