SELECT shobj_description(r.oid, 'pg_authid'),
    EXISTS (SELECT 1 FROM pg_stat_activity a WHERE a.usesysid = r.oid)
FROM pg_roles r
WHERE r.rolname = $1
