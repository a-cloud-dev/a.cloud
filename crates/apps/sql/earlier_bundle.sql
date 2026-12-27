SELECT coalesce(encoded.bytes, p.bundle) AS bytes, encoded.bytes IS NOT NULL AS is_encoded
FROM plugin_component_reachable_editions e
JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (e.plugin_id, e.digest)
CROSS JOIN LATERAL (
    SELECT CASE $5 WHEN 'br' THEN p.bundle_br WHEN 'gzip' THEN p.bundle_gzip END AS bytes
) AS encoded
WHERE e.scope = $1 AND e.plugin_id = $2 AND p.bundle_digest = $3 AND e.replaced_at > $4
LIMIT 1
