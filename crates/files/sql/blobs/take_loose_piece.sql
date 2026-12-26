DELETE FROM loose_pieces
WHERE piece = (
    SELECT piece FROM loose_pieces
    WHERE since < $1
    ORDER BY since
    LIMIT 1
    FOR UPDATE SKIP LOCKED
)
RETURNING piece
