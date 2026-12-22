WITH relations AS (
    SELECT c.oid, c.relname, c.relkind FROM pg_class c
    JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = $1
),
tables AS (
    SELECT r.oid, r.relname, a.attnum AS tenant
    FROM relations r
    LEFT JOIN pg_attribute a
      ON a.attrelid = r.oid AND a.attname = 'tenant' AND NOT a.attisdropped
         AND a.atttypid = 'text'::regtype AND a.attnotnull AND a.attgenerated = ''
    WHERE r.relkind = 'r'
)
SELECT 'only tables, indexes and sequences: ' || relname FROM relations
WHERE relkind NOT IN ('r', 'i', 'S')
UNION ALL
SELECT 'no functions' FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
WHERE n.nspname = $1
UNION ALL
SELECT 'no types' FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
WHERE n.nspname = $1 AND t.typrelid = 0 AND t.typelem = 0
UNION ALL
SELECT 'no triggers' FROM pg_trigger t JOIN relations r ON r.oid = t.tgrelid
WHERE NOT t.tgisinternal
UNION ALL
SELECT 'no rules' FROM pg_rewrite w JOIN relations r ON r.oid = w.ev_class
UNION ALL
SELECT 'no inheritance' FROM pg_inherits i JOIN relations r ON r.oid = i.inhrelid
UNION ALL
SELECT 'no own policies' FROM pg_policy p JOIN relations r ON r.oid = p.polrelid
WHERE p.polname <> 'acloud_tenant'
UNION ALL
SELECT 'every table needs "tenant text NOT NULL": ' || relname FROM tables WHERE tenant IS NULL
UNION ALL
SELECT 'every unique key includes tenant: ' || t.relname
FROM pg_index i JOIN tables t ON t.oid = i.indrelid
WHERE (i.indisunique OR i.indisexclusion)
  AND NOT EXISTS (
      SELECT 1 FROM generate_series(0, i.indnkeyatts - 1) AS k (n)
      WHERE i.indkey[k.n] = t.tenant)
UNION ALL
SELECT 'every foreign key maps tenant to tenant: ' || t.relname
FROM pg_constraint f
JOIN tables t ON t.oid = f.conrelid
LEFT JOIN tables target ON target.oid = f.confrelid
WHERE f.contype = 'f'
  AND (target.oid IS NULL
       OR array_position(f.conkey, t.tenant) IS NULL
       OR array_position(f.conkey, t.tenant)
          IS DISTINCT FROM array_position(f.confkey, target.tenant))
