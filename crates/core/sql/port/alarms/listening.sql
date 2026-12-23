SELECT EXISTS (
    SELECT 1 FROM plugin_component_scopes s
    JOIN plugin_component_subscriptions a ON a.scope = s.scope
    WHERE s.active_generation > 0 AND a.source = 'platform' AND a.name = 'collection.alarm')
