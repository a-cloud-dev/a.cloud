SELECT coalesce(encoded.bytes, p.bundle) AS bytes, encoded.bytes IS NOT NULL AS is_encoded
FROM plugin_component_pages p
CROSS JOIN LATERAL (
    SELECT CASE $4 WHEN 'br' THEN p.bundle_br WHEN 'gzip' THEN p.bundle_gzip END AS bytes
) AS encoded
WHERE p.plugin_id = $1 AND p.digest = $2 AND p.bundle_digest = $3
