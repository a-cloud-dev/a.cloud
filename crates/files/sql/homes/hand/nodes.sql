WITH handed AS (
    UPDATE nodes n
    SET owner_id = $3,
        parent_id = CASE WHEN n.parent_id = home.id THEN $4 ELSE n.parent_id END,
        etag = CASE WHEN n.parent_id = home.id THEN fresh_etag() ELSE n.etag END,
        modified_by = NULLIF(n.modified_by, $2),
        draft_by = NULLIF(n.draft_by, $2)
    FROM nodes home
    WHERE n.id = ANY($1) AND home.owner_id = $2 AND home.parent_id IS NULL
    RETURNING n.parent_id, n.size, n.trashed_at
)
SELECT count(*)::bigint,
    COALESCE(sum(size) FILTER (WHERE parent_id = $4 AND trashed_at IS NULL), 0)::bigint
FROM handed
