SELECT *
FROM (
    SELECT a.*, coalesce(sum(a.size) OVER (ORDER BY a.seq) - a.size, 0) AS before,
           count(*) OVER () AS found
    FROM (
        SELECT x.uid AS changed_uid, x.seq, o.etag, o.component, o.data, o.class,
               coalesce(o.size, 0)::bigint AS size
        FROM (
            SELECT DISTINCT ON (uri) uri, uid, seq
            FROM dav_changes
            WHERE collection_id = $1 AND seq > $2
            ORDER BY uri, seq DESC
        ) x
        LEFT JOIN dav_objects o ON o.collection_id = $1 AND o.uid = x.uid
        ORDER BY x.seq
        LIMIT $3
    ) a
) b
WHERE b.before < $4
ORDER BY b.seq
