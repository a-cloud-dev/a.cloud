WITH listening AS (
    {{listening}}
),
roots AS (
    SELECT tenant, plugin_id, root_id, name, etag, is_gone, checked_at
    FROM plugin_file_seen WHERE scope = $1 AND node_id = root_id
)
SELECT coalesce(l.tenant, r.tenant) AS tenant, coalesce(l.plugin_id, r.plugin_id) AS plugin_id,
    coalesce(l.root_id, r.root_id) AS root_id
FROM listening l
FULL JOIN roots r USING (tenant, plugin_id, root_id)
LEFT JOIN nodes n ON n.id = coalesce(l.root_id, r.root_id)
WHERE l.root_id IS NULL
    OR r.root_id IS NULL
    OR r.checked_at <= $2
    OR (NOT r.is_gone AND ((n.etag, n.name) IS DISTINCT FROM (r.etag, r.name) OR n.trashed_at IS NOT NULL))
LIMIT 200
