WITH reowned AS (
    UPDATE shares SET sharer_id = $2
    WHERE sharer_id = $1 AND node_id IN (SELECT id FROM nodes WHERE owner_id = $2)
    RETURNING id
)
DELETE FROM shares
WHERE user_id = $2 AND node_id IN (SELECT id FROM nodes WHERE owner_id = $2)
