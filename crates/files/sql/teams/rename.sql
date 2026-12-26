WITH folder AS (
    UPDATE team_folders SET name = $3 WHERE id = $1
)
UPDATE nodes SET name = $3, etag = fresh_etag() WHERE id = $2
