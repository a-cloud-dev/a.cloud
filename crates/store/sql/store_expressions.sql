WITH relations AS (
    SELECT c.oid FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = $1
)
SELECT pg_get_expr(d.adbin, d.adrelid)
FROM pg_attrdef d
JOIN relations r ON r.oid = d.adrelid
JOIN pg_attribute a ON a.attrelid = d.adrelid AND a.attnum = d.adnum
WHERE a.attname <> 'tenant'
UNION ALL
SELECT pg_get_expr(c.conbin, c.conrelid)
FROM pg_constraint c JOIN relations r ON r.oid = c.conrelid
WHERE c.conbin IS NOT NULL
UNION ALL
SELECT pg_get_expr(i.indpred, i.indrelid)
FROM pg_index i JOIN relations r ON r.oid = i.indrelid
WHERE i.indpred IS NOT NULL
UNION ALL
SELECT pg_get_indexdef(i.indexrelid, k.n, true)
FROM pg_index i JOIN relations r ON r.oid = i.indrelid
CROSS JOIN LATERAL generate_series(1, i.indnkeyatts) AS k (n)
WHERE i.indkey[k.n - 1] = 0
