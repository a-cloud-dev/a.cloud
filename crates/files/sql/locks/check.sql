SELECT p.idx, l.token, l.owner_id, n.owner_id AS node_owner
FROM unnest($1::bigint[], $3::boolean[], $4::boolean[]) WITH ORDINALITY AS p(node, below, own, idx)
JOIN node_locks l ON l.expires_at > $2
JOIN nodes n ON n.id = l.node_id
WHERE (l.node_id = p.node AND (p.own OR l.is_infinite))
   OR (l.is_infinite AND l.node_id <> p.node AND node_has_ancestor(p.node, l.node_id))
   OR (p.below AND l.node_id <> p.node AND node_has_ancestor(l.node_id, p.node))
