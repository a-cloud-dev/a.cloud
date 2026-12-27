WITH RECURSIVE asked AS (
    SELECT oid AS rel FROM pg_class
    WHERE relnamespace = pg_my_temp_schema() AND relname LIKE 'snapshot\_read\_%'
), reads (rel, col) AS (
    SELECT d.refobjid, d.refobjsubid
    FROM asked JOIN pg_rewrite r ON r.ev_class = asked.rel
    JOIN pg_depend d ON d.classid = 'pg_rewrite'::regclass AND d.objid = r.oid
    WHERE d.refclassid = 'pg_class'::regclass AND d.refobjid <> asked.rel
    UNION
    SELECT d.refobjid, d.refobjsubid
    FROM reads JOIN pg_rewrite r ON r.ev_class = reads.rel
    JOIN pg_depend d ON d.classid = 'pg_rewrite'::regclass AND d.objid = r.oid
    WHERE d.refclassid = 'pg_class'::regclass AND d.refobjid <> reads.rel
), columns AS (
    SELECT DISTINCT c.oid AS rel, c.relname, a.attnum, a.attname
    FROM reads JOIN pg_class c ON c.oid = reads.rel AND c.relkind = 'r'
    JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = reads.col AND a.attnum > 0
), needed AS (
    SELECT rel, relname, attnum, 'update of ' || attname AS change, 16 AS bit FROM columns
    UNION ALL
    SELECT DISTINCT rel, relname, NULL::smallint, change, bit
    FROM columns, (VALUES ('insert', 4), ('delete', 8), ('truncate', 32)) AS ways (change, bit)
), found AS (
    SELECT needed.relname, needed.change,
           count(t.oid) FILTER (WHERE t.tgqual IS NULL) AS always,
           count(t.oid) AS at_all
    FROM needed
    LEFT JOIN pg_trigger t ON t.tgrelid = needed.rel
        AND t.tgfoid = 'raise_plugin_rights_revision()'::regprocedure
        AND t.tgenabled IN ('O', 'A') AND (t.tgtype & needed.bit) <> 0
        AND (needed.attnum IS NULL OR t.tgattr::text = ''
             OR needed.attnum = ANY (t.tgattr::int2[]))
    GROUP BY needed.relname, needed.change
)
SELECT relname::text, change,
       CASE WHEN always > 0 THEN 'always' WHEN at_all > 0 THEN 'on a condition' ELSE 'never' END
FROM found ORDER BY 1, 2
