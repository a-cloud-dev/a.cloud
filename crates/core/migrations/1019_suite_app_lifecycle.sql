INSERT INTO settings (key, value)
SELECT 'suite.app.' || app.id, 'false'
FROM settings AS old
CROSS JOIN (VALUES ('projects'), ('wiki')) AS app(id)
WHERE old.key = 'instance.apps_off'
  AND app.id = ANY(string_to_array(old.value, ','))
ON CONFLICT (key) DO NOTHING;
