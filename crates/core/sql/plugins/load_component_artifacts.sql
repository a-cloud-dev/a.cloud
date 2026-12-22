SELECT a.plugin_id, a.digest, a.authority, t.trusted, t.generation AS authority_epoch,
       p.enabled AND p.status = 'active' AS enabled, p.component_generation AS plugin_epoch,
       COALESCE((SELECT array_agg(i.interface_id ORDER BY i.interface_id)
                 FROM plugin_component_imports i
                 WHERE (i.plugin_id, i.digest) = (a.plugin_id, a.digest)), '{}') AS imports,
       COALESCE((SELECT array_agg(i.required ORDER BY i.interface_id)
                 FROM plugin_component_imports i
                 WHERE (i.plugin_id, i.digest) = (a.plugin_id, a.digest)), '{}') AS required,
       COALESCE((SELECT array_agg(e.interface_id ORDER BY e.interface_id)
                 FROM plugin_component_exports e
                 WHERE (e.plugin_id, e.digest) = (a.plugin_id, a.digest)), '{}') AS exports
FROM unnest($1::text[], $2::text[]) AS wanted(plugin_id, digest)
JOIN plugin_component_artifacts a USING (plugin_id, digest)
JOIN plugins p ON p.id = a.plugin_id AND p.runtime = 'component'
JOIN plugin_component_authorities t ON t.id = a.authority
ORDER BY a.plugin_id
