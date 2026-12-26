SELECT
    (SELECT count(*) FROM nodes WHERE owner_id = $1 AND NOT is_dir)::bigint AS files,
    (SELECT count(*) FROM nodes WHERE owner_id = $1 AND is_dir AND parent_id IS NOT NULL)::bigint AS folders,
    COALESCE((SELECT r.size FROM nodes r WHERE r.owner_id = $1 AND r.parent_id IS NULL), 0)::bigint AS bytes,
    COALESCE((SELECT sum(t.size) FROM nodes t WHERE t.owner_id = $1 AND t.trashed_at IS NOT NULL), 0)::bigint AS trashed_bytes,
    COALESCE((SELECT f.version_bytes FROM file_counts f WHERE f.owner_id = $1), 0) AS version_bytes,
    (SELECT count(*) FROM shares WHERE sharer_id = $1 AND token IS NOT NULL)::bigint AS links,
    (SELECT count(*) FROM shares s JOIN nodes n ON n.id = s.node_id
        WHERE n.owner_id = $1 AND s.token IS NULL)::bigint AS shared_with_others,
    (SELECT count(*) FROM app_tokens WHERE user_id = $1)::bigint AS app_tokens
