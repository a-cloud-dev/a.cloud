SELECT a.consumer, a.consumer_digest, a.interface_id, a.provider, a.provider_digest, a.serial
FROM plugin_component_approvals a
WHERE a.scope = $1
  AND (a.consumer, a.consumer_digest) IN (SELECT * FROM unnest($2::text[], $3::text[]))
  AND (a.provider, a.provider_digest) IN (SELECT * FROM unnest($2::text[], $3::text[]))
ORDER BY a.serial
