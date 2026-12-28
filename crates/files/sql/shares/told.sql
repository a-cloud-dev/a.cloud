SELECT n.name, COALESCE(p.username, g.name, 'public link') AS receiver
FROM {{shares}}
WHERE s.id = $1
