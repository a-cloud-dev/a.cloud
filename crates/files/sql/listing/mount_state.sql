WITH
{{my_shares}}
SELECT string_agg(x.id::text || ':' || x.etag || ':' || x.bits::text, ',' ORDER BY x.id)
FROM (
    SELECT n.id, n.etag, share_bits($1, n.id, $2) AS bits
    FROM (SELECT DISTINCT node_id FROM my) m
    JOIN nodes n ON n.id = m.node_id AND NOT owns($1, n.id, n.owner_id)
) x
WHERE x.bits > 0
