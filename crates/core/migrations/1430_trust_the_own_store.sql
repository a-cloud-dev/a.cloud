INSERT INTO plugin_component_authorities (id, trusted)
SELECT public_key_ed25519, true
FROM plugin_registries
WHERE id = 'official'
  AND enabled
  AND public_key_ed25519 = '0972a310a0a87adf66533305cd89820e2076791b7e1f1bae330cff0c9a2fe49f'
ON CONFLICT (id) DO NOTHING;
