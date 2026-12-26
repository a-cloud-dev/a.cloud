SELECT
    EXISTS (SELECT 1 FROM open_uploads WHERE person = $1 AND name = $2) AS is_open,
    count(*) FILTER (WHERE upload = $2) AS siblings,
    coalesce(sum(size), 0)::bigint AS taken
FROM upload_pieces
WHERE person = $1 AND NOT (upload = $2 AND chunk = $3)
