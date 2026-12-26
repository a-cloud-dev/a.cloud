WITH folder AS (
    UPDATE team_folders SET deleted_at = $3 WHERE id = $1
)
UPDATE nodes SET trashed_at = $3, etag = fresh_etag() WHERE id = $2
