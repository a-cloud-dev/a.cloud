SELECT c.id, c.author_id, u.display_name AS author, c.body, c.created_at,
       ($2 OR c.author_id IS NOT DISTINCT FROM $3) AS can_delete
FROM file_comments c
LEFT JOIN users u ON u.id = c.author_id
WHERE c.node_id = $1
ORDER BY c.id
LIMIT $4
