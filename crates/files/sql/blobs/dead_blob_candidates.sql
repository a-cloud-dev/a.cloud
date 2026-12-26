SELECT blob
FROM dead_blobs
WHERE dead_since < $1 AND blob > $2
ORDER BY blob
LIMIT $3
