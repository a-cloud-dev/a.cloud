INSERT INTO shares (node_id, sharer_id, user_id, group_id, token, password, permissions, expires_at, created_at)
SELECT new.node, $2, new.person, new.team, new.token,
       CASE WHEN new.token IS NOT NULL THEN $6 END,
       $7,
       COALESCE($8, CASE WHEN new.token IS NOT NULL THEN $9::bigint END),
       $10
FROM unnest($1::bigint[], $3::bigint[], $4::bigint[], $5::text[]) AS new(node, person, team, token)
RETURNING id
