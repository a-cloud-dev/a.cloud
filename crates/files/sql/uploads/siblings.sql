SELECT
    EXISTS (SELECT 1 FROM open_uploads WHERE person = $1 AND name = $2) AS is_open,
    (SELECT count(*) FROM upload_pieces WHERE person = $1 AND upload = $2 AND chunk <> $3) AS siblings,
    (SELECT cap FROM open_uploads WHERE person = $1 AND name = $2) AS cap
