SELECT m.digest, p.manifest_json, p.bundle_digest, p.assets_digest, a.version AS release,
    r.installed_by, s.url AS source, l.sha256 AS logo_digest
FROM plugin_component_live_members m
JOIN plugins i ON i.id = m.plugin_id
JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (m.plugin_id, m.digest)
LEFT JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (m.plugin_id, m.digest)
LEFT JOIN plugins r ON (r.id, r.version) = (a.plugin_id, a.version)
LEFT JOIN plugin_registries s ON s.id = r.source_registry_id
LEFT JOIN plugin_artwork l ON (l.owner, l.app, l.path) = ($4, i.id, i.manifest_json ->> 'icon')
WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3
