WITH RECURSIVE
{{my_shares}},
grants AS (
    SELECT m.node_id,
           bit_or(grant_bits(m.sharer_id, m.node_id, m.permissions, $2, 0)) AS bits
    FROM my m
    GROUP BY m.node_id
),
owners AS (
    SELECT $1::bigint AS id
    UNION
    SELECT n.owner_id
    FROM grants g
    JOIN nodes n ON n.id = g.node_id
    WHERE g.bits > 0
),
below AS (
    SELECT f.id
    FROM nodes f
    WHERE $6::text = 'below' AND f.id = ANY ($7::bigint[])
    UNION
    SELECT f.id
    FROM below b
    JOIN nodes f ON f.parent_id = b.id AND f.is_dir AND f.trashed_at IS NULL
),
cand AS MATERIALIZED (
    SELECT c.id
    FROM nodes c
    WHERE c.owner_id IN (SELECT id FROM owners)
      AND lower(c.name COLLATE "und-x-icu") LIKE lower($3::text COLLATE "und-x-icu")
      AND c.parent_id IS NOT NULL
      AND c.trashed_at IS NULL
      AND ($8::boolean IS NULL OR c.is_dir = $8)
      AND (c.is_dir OR cardinality($9::text[]) = 0 OR lower(c.mime) LIKE ANY ($9::text[]))
      AND (
          $6::text = 'any'
          OR ($6::text = 'root' AND c.parent_id = (SELECT r.id FROM nodes r WHERE r.owner_id = $1 AND r.parent_id IS NULL))
          OR ($6::text = 'folder' AND c.parent_id = ANY ($7::bigint[]))
          OR ($6::text = 'below' AND (c.id = ANY ($7::bigint[]) OR c.parent_id IN (SELECT b.id FROM below b)))
          OR ($6::text = 'shared' AND c.owner_id <> $1)
      )
    ORDER BY c.mtime DESC, c.id
    LIMIT $5
),
up AS (
    SELECT c.id AS cid, p.id, p.parent_id, p.trashed_at, 0 AS depth
    FROM cand c
    JOIN nodes p ON p.id = c.id
    UNION ALL
    SELECT up.cid, p.id, p.parent_id, p.trashed_at, up.depth + 1
    FROM up
    JOIN nodes p ON p.id = up.parent_id
    WHERE up.depth <= 100
),
ok AS (
    SELECT up.cid,
           bool_and(up.trashed_at IS NULL)
               AND count(*) FILTER (WHERE up.parent_id IS NULL) = 1 AS is_live,
           COALESCE(bit_or(g.bits), 0) AS granted
    FROM up
    LEFT JOIN grants g ON g.node_id = up.id
    GROUP BY up.cid
)
SELECT
    {{entry_one}},
    CASE WHEN n.owner_id = $1 THEN 31 ELSE ok.granted END AS permissions,
    {{is_mount}} AS is_mount
FROM ok
JOIN nodes n ON n.id = ok.cid
JOIN users o ON o.id = n.owner_id
WHERE ok.is_live AND (n.owner_id = $1 OR ok.granted > 0)
  AND ($6::text <> 'shared' OR share_bits($1, n.parent_id, $2) = 0)
  AND ($6::text <> 'folder' OR (
        SELECT CASE WHEN f.owner_id = $1 THEN 31 ELSE share_bits($1, f.id, $2) END
        FROM nodes f WHERE f.id = ANY ($7::bigint[])
      ) > 0)
ORDER BY n.mtime DESC, n.id
LIMIT $4
