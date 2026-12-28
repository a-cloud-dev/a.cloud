UPDATE plugin_registries
SET public_key_ed25519 = '0972a310a0a87adf66533305cd89820e2076791b7e1f1bae330cff0c9a2fe49f',
    etag = '', cached_index_json = '{}', synced_at = NULL, sync_error = ''
WHERE id = 'official'
  AND public_key_ed25519 = '4fbe307623e688eea1a533d7ec78e674064e54e0e3ce5c3a33103e1392fcad57';
