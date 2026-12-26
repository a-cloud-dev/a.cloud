INSERT INTO file_comments (node_id, author_id, body, created_at)
VALUES ($1, $2, $3, $4)
RETURNING id, author_id, (SELECT display_name FROM users WHERE id = $2) AS author, body, created_at,
          TRUE AS can_delete
