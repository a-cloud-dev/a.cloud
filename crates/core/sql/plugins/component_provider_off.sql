SELECT EXISTS (
    SELECT 1
    FROM plugin_component_edges e
    JOIN plugins p ON p.id = e.provider
    WHERE e.scope = $1 AND e.generation = $2 AND e.consumer = $3 AND e.interface_id = $4
      AND NOT (p.enabled AND p.status = 'active'))
