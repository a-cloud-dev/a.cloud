INSERT INTO plugin_component_scopes AS s (scope) VALUES ($1)
ON CONFLICT (scope) DO UPDATE SET revision = s.revision
RETURNING revision, active_generation
