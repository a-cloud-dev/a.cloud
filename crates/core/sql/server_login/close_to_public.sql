SELECT format('REVOKE EXECUTE ON FUNCTION %s FROM PUBLIC', p.oid::regprocedure)
FROM pg_proc p
WHERE current_setting('is_superuser') = 'on'
  AND p.pronamespace = 'pg_catalog'::regnamespace
  AND (p.proname LIKE 'lo\_%'
       OR p.proname LIKE 'pg\_advisory%'
       OR p.proname LIKE 'pg\_try\_advisory%'
       OR p.proname LIKE 'pg\_sleep%'
       OR p.proname = 'pg_notify')
  AND EXISTS (
      SELECT 1 FROM aclexplode(coalesce(p.proacl, acldefault('f', p.proowner))) a
      WHERE a.grantee = 0 AND a.privilege_type = 'EXECUTE')
UNION ALL
SELECT format('REVOKE TEMPORARY ON DATABASE %I FROM PUBLIC', d.datname)
FROM pg_database d
WHERE current_setting('is_superuser') = 'on'
  AND d.datname = current_database()
  AND EXISTS (
      SELECT 1 FROM aclexplode(coalesce(d.datacl, acldefault('d', d.datdba))) a
      WHERE a.grantee = 0 AND a.privilege_type = 'TEMPORARY')
UNION ALL
SELECT format('GRANT EXECUTE ON FUNCTION %s TO %I', p.oid::regprocedure, o.rolname)
FROM pg_proc p, pg_roles o
WHERE current_setting('is_superuser') = 'on'
  AND p.pronamespace = 'pg_catalog'::regnamespace
  AND (p.proname LIKE 'pg\_advisory%'
       OR p.proname LIKE 'pg\_try\_advisory%'
       OR p.proname = 'pg_notify')
  AND NOT o.rolsuper
  AND o.oid IN (
      SELECT own.proowner FROM pg_proc own JOIN pg_namespace n ON n.oid = own.pronamespace
      WHERE n.nspname IN ('public', 'acloud_plugin_host'))
