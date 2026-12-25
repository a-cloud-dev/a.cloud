SELECT EXISTS (
    SELECT 1
    FROM node_locks l
    WHERE l.token = p.token
      AND l.expires_at > $1
      AND ((l.node_id = p.node AND (p.own OR l.is_infinite))
           OR (l.is_infinite AND l.node_id <> p.node AND node_has_ancestor(p.node, l.node_id)))
)
FROM unnest($2::bigint[], $3::boolean[], $4::text[]) WITH ORDINALITY AS p(node, own, token, idx)
ORDER BY p.idx
