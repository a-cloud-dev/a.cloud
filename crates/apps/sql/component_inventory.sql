SELECT a.plugin_id, a.digest, a.blob_hash, a.version, a.authority, a.author_key, t.trusted, a.manifest_json,
       p.enabled AND p.status = 'active' AS enabled, p.source_registry_id,
       COALESCE((SELECT array_agg(i.interface_id ORDER BY i.interface_id)
                 FROM plugin_component_imports i
                 WHERE (i.plugin_id, i.digest) = (a.plugin_id, a.digest)), '{}') AS imports,
       COALESCE((SELECT array_agg(i.required ORDER BY i.interface_id)
                 FROM plugin_component_imports i
                 WHERE (i.plugin_id, i.digest) = (a.plugin_id, a.digest)), '{}') AS required,
       COALESCE((SELECT array_agg(e.interface_id ORDER BY e.interface_id)
                 FROM plugin_component_exports e
                 WHERE (e.plugin_id, e.digest) = (a.plugin_id, a.digest)), '{}') AS exports
FROM plugin_component_artifacts a
JOIN plugins p ON p.id = a.plugin_id AND p.runtime = 'component'
JOIN plugin_component_authorities t ON t.id = a.authority
ORDER BY a.plugin_id, a.version, a.digest
