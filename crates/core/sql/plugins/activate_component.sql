INSERT INTO plugin_component_active
    (consumer, consumer_digest, provider, provider_digest, interface_id,
     consumer_generation, provider_generation,
     consumer_authority_generation, provider_authority_generation)
SELECT a.consumer, a.consumer_digest, a.provider, a.provider_digest, a.interface_id,
       c.component_generation, p.component_generation, ct.generation, pt.generation
FROM plugin_component_approvals a
JOIN plugins c ON c.id = a.consumer
JOIN plugins p ON p.id = a.provider
JOIN plugin_component_artifacts ca ON (ca.plugin_id, ca.digest) = (a.consumer, a.consumer_digest)
JOIN plugin_component_artifacts pa ON (pa.plugin_id, pa.digest) = (a.provider, a.provider_digest)
JOIN plugin_component_authorities ct ON ct.id = ca.authority
JOIN plugin_component_authorities pt ON pt.id = pa.authority
WHERE (a.consumer, a.consumer_digest, a.provider, a.provider_digest, a.interface_id)
    = ($1, $2, $3, $4, $5)
  AND c.component_revision = $6
  AND c.runtime = 'component' AND p.runtime = 'component'
  AND c.enabled AND p.enabled AND c.status = 'active' AND p.status = 'active'
  AND ct.trusted AND pt.trusted
FOR UPDATE OF a FOR SHARE OF ct, pt
ON CONFLICT (consumer, interface_id) DO UPDATE SET
    activation_epoch = DEFAULT,
    consumer_digest = excluded.consumer_digest,
    provider = excluded.provider,
    provider_digest = excluded.provider_digest,
    consumer_generation = excluded.consumer_generation,
    provider_generation = excluded.provider_generation,
    consumer_authority_generation = excluded.consumer_authority_generation,
    provider_authority_generation = excluded.provider_authority_generation
